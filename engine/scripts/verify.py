#!/usr/bin/env python3
"""从 engine/ 运行验证。每次执行在独立目录构建托管脚本、写日志与报告。"""
from __future__ import annotations

import argparse
from collections import Counter
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

from check_autotest_report import MODES, read_report

SCRIPTS = Path(__file__).resolve().parent
ENGINE = SCRIPTS.parent
SUITES = ("contract", "rust", "luma", "text", "gpu", *MODES)
PAYLOAD = ("scripts", "assets", "fonts", "plugins", "packages", "templates", "shaders")


def plan(requested: list[str]) -> list[str]:
    """合并所选套件。多个图形用例共享一次构建，每个用例独享一份工程。"""
    selected = set(requested)
    if not selected:
        selected.update(("contract", "rust"))
    if "all" in selected:
        selected.update(SUITES)
    if selected.intersection(MODES):
        selected.update(("contract", "build"))
    return [key for key in ("contract", "luma", "rust", "text", "gpu", "build", *MODES)
            if key in selected]


# 自动化沙箱内各组应实际执行的断言下限。新增断言不要求冻结汇总计数。
STARTUP_CHECKS = {
    "ReflectProperties": 20, "GetSetFieldValue": 5, "ModifyScriptSourceFile": 3,
    "SaveRestore": 7, "RendererFFI": 9, "AudioAsset": 13, "PrefabScene": 11,
    "PlayerBuild": 3, "PbrMaterial": 6, "Profiler": 3, "BuildSettings": 4,
    "Animation": 4, "MaterialTexture": 3, "AnimStateMachine": 5, "EngineApi": 6,
    "Templates": 4, "Package": 6, "Plugin": 5,
}


def check_result(directory: Path, mode: str) -> dict:
    result = read_report(directory / "autotest", MODES[mode])
    log = (directory / "editor.log").read_text(encoding="utf-8", errors="replace")
    startup = re.findall(r"\[TestRunner\][^\n]*PASS=(\d+), FAIL=(\d+)", log)
    checks = Counter(re.findall(r"\[TestRunner\] PASS: (\w+) -", log))
    total = sum(checks.values())
    if startup != [(str(total), "0")] or "[TestRunner] FAIL:" in log:
        raise ValueError("启动自检缺失、失败或与明细不符")
    for name, count in STARTUP_CHECKS.items():
        if checks[name] < count:
            raise ValueError(f"启动自检 {name} 至少应有 {count} 个断言，实际 {checks[name]} 个")
    tag = "IntentTest" if mode == "intent" else "VisualCheck"
    records = re.findall(rf"\[{tag}\] (PASS|FAIL) (\S+) -", log)
    if records != [("PASS", step["path"]) for step in result["steps"]]:
        raise ValueError(f"{tag} 日志与测试明细不一致")
    return {"startup": total, "cases": len(records), "frames": result["metrics"]["frames"]}


class Verification:
    def __init__(self, out: Path, options: argparse.Namespace):
        self.out = out
        self.options = options
        self.cargo = ["cargo"]
        if options.cargo_config:
            self.cargo += ["--config", str(options.cargo_config.resolve())]
        self.target = Path(os.environ.get("CARGO_TARGET_DIR", ENGINE / "target")).resolve() / "debug"
        self.editor = self.target / ("mono_editor_demo.exe" if os.name == "nt" else "mono_editor_demo")
        self.results = {}

    def run(self, command, *, cwd=ENGINE, env=None, name=None):
        destination = self.out / (name or self.stage + ".log")
        with destination.open("ab") as log:
            log.write(("$ " + " ".join(map(str, command)) + "\n").encode())
            log.flush()
            subprocess.run(command, cwd=cwd, env=env, check=True, stdout=log,
                           stderr=subprocess.STDOUT, timeout=self.options.timeout)

    def contract(self):
        self.run([sys.executable, "scripts/check_ffi_contract.py"])
        self.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", "scripts/tests"])

    def rust(self):
        self.run(self.cargo + ["test", "--workspace", "--no-fail-fast"])
        self.run(self.cargo + ["test", "-p", "hezhou-player", "--features", "mono-host"])

    def luma(self):
        root = self.options.luma.resolve()
        if not (root / "Cargo.toml").is_file():
            raise ValueError("验证框架自身请通过 --luma 指定 luma-ui 源码目录")
        for args in (["fmt", "--all", "--check"],
                     ["test", "--locked", "--no-default-features"],
                     ["test", "--locked", "--workspace", "--all-features", "--all-targets"],
                     ["clippy", "--locked", "--workspace", "--all-features", "--all-targets",
                      "--", "-D", "warnings"]):
            self.run(["cargo", *args], cwd=root)

    def text(self):
        self.run(self.cargo + ["run", "-p", "hezhou-ui", "--example", "text_profile"])
        raw = (self.out / "text.log").read_text(encoding="utf-8", errors="replace")
        result = re.search(r"^cold_ms=([\d.]+) median_us=([\d.]+) p95_us=([\d.]+) "
                           r"vertices=(\d+) batches=(\d+) first_upload_bytes=(\d+)$", raw, re.M)
        if not result:
            raise ValueError("文本基准缺少采样结果")
        metrics = dict(zip(("cold_ms", "median_us", "p95_us", "vertices", "batches", "first_upload_bytes"),
                           [float(x) for x in result.groups()[:3]] + [int(x) for x in result.groups()[3:]]))
        budget = self.options.text_budget_us
        if budget is not None and metrics["p95_us"] > budget:
            raise ValueError(f"100 条文本 P95 为 {metrics['p95_us']} µs，超出预算 {budget} µs")
        return metrics

    def gpu(self):
        self.run(self.cargo + ["test", "-p", "hezhou-rhi-vulkan", "-p", "hezhou-render-pipeline",
                               "--lib", "--tests", "--",
                               "--ignored", "--test-threads=1"])
        self.run(self.cargo + ["test", "-p", "hezhou-player", "--features", "mono-host", "--test",
                               "window_host", "--", "--ignored", "--test-threads=1"])

    def build(self):
        # TestRunner 的真实打包自检依赖与编辑器同目录的 Player。
        self.run(self.cargo + ["build", "-p", "hezhou-player", "--bin", "hezhou-player",
                               "--features", "mono-host"])
        self.run(self.cargo + ["build", "--bin", "mono_editor_demo", "--features", "mono"])
        mcs = self.options.mcs or shutil.which("mcs")
        if not mcs:
            raise ValueError("未找到 Mono 编译器，请通过 --mcs 指定路径")
        self.run([mcs, "-target:library", "-define:MONO", "-out:" + str(self.out / "EditorScript.dll"),
                  "@editor-sources.rsp"], cwd=SCRIPTS)

    def execute(self, mode: str):
        sandbox = self.out / mode
        sandbox.mkdir()
        for folder in PAYLOAD:
            shutil.copytree(ENGINE / folder, sandbox / folder,
                            ignore=shutil.ignore_patterns("bin", "obj", "__pycache__") if folder == "scripts" else None)
        dll = sandbox / "scripts/bin/Mono/EditorScript.dll"
        dll.parent.mkdir(parents=True)
        shutil.copy2(self.out / dll.name, dll)
        env = {k: v for k, v in os.environ.items() if not k.startswith("HEZHOU_AUTOTEST")}
        env.update(HEZHOU_AUTOTEST_MODE=mode, HEZHOU_AUTOTEST_DIR="autotest",
                   HEZHOU_AUTOTEST_DURATION="60", HEZHOU_AUTOTEST_INTERVAL="0.15")
        if sys.platform.startswith("linux"):
            libs = [str(p.parent) for p in self.target.glob("build/hezhou-dfx*/**/libhezhou_dfx.so")]
            env["LD_LIBRARY_PATH"] = os.pathsep.join([*libs, env.get("LD_LIBRARY_PATH", "")])
        self.run([self.editor, "--auto-test"], cwd=sandbox, env=env, name=mode + "/editor.log")
        metrics = check_result(sandbox, mode)
        self.run([sys.executable, "scripts/check_autotest_report.py", sandbox / "autotest"])
        if mode == "visual":
            self.run([sys.executable, "scripts/check_visual.py", sandbox / "autotest"])
        return metrics

    def verify(self, stages):
        for stage in stages:
            self.stage = stage
            print(f"[{stage}]", flush=True)
            start = time.monotonic()
            try:
                metrics = self.execute(stage) if stage in MODES else getattr(self, stage)()
                record = {"ok": True, **(metrics or {})}
            except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
                record = {"ok": False, "reason": str(error)}
                print(error, file=sys.stderr)
            record["seconds"] = round(time.monotonic() - start, 3)
            self.results[stage] = record
            (self.out / "results.json").write_text(
                json.dumps(self.results, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
            if not record["ok"]:
                return 1
        return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suites", nargs="*", help=", ".join((*SUITES, "all")))
    parser.add_argument("--out", type=Path, default=ENGINE / "test-results")
    parser.add_argument("--luma", type=Path, default=ENGINE.parent.parent / "luma-ui")
    parser.add_argument("--mcs")
    parser.add_argument("--cargo-config", type=Path)
    parser.add_argument("--text-budget-us", type=float,
                        help="启用 text 测试，限制 100 条标签测量和顶点生成的 P95 微秒数")
    parser.add_argument("--timeout", type=int, default=1800, help="每条命令允许的秒数")
    args = parser.parse_args()
    if set(args.suites).difference(SUITES, {"all"}) or args.timeout <= 0:
        parser.error("请检查套件名和超时参数")
    if args.text_budget_us is not None:
        if not math.isfinite(args.text_budget_us) or args.text_budget_us <= 0:
            parser.error("文本耗时预算必须是正数")
        args.suites.append("text")
    args.out.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="run-", dir=args.out.resolve()))
    print(out, flush=True)
    return Verification(out, args).verify(plan(args.suites))


if __name__ == "__main__":
    sys.exit(main())
