#!/usr/bin/env python3
"""检查 Rust 与 C# 的 FfiContext 布局，以及各个入口的字段装配。

这个检查不依赖 Mono/UI，可在 CI 的接口测试阶段先跑，避免新增 FFI 时
漏装函数指针或字段顺序错位。
"""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
RUST_CONTEXT = ROOT / "engine" / "scripting" / "src" / "ffi_context" / "mod.rs"
CSHARP_CONTEXT = ROOT / "engine" / "scripts" / "UI.cs"
EXAMPLES = ROOT / "engine" / "examples" / "src"
ASSEMBLIES = {
    "Editor": EXAMPLES / "editor" / "bindings.rs",
    "Mono thunk": EXAMPLES / "mono_ui_thunk_demo.rs",
}

# 当前 FfiContext 字段基线（343 + 控件与渲染接口 16 + 体素与像素关卡命令 2 + 按钮图标与输入焦点 2 = 363）。
# 新增/删除 FFI 字段时必须同步更新此常量：强制字段变更被显式评审，
# 避免只改了 Rust 或只改了 C# 导致运行时函数指针错位。
EXPECTED_FIELD_COUNT = 363


def fields_between(text: str, start_pattern: str, field_pattern: str) -> list[str]:
    match = re.search(start_pattern, text)
    if not match:
        raise SystemExit(f"未找到起始标记: {start_pattern}")
    start = match.end()
    depth = 1
    i = start
    while i < len(text) and depth > 0:
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
        i += 1
    if depth != 0:
        raise SystemExit(f"结构体花括号不匹配: {start_pattern}")
    body = text[start : i - 1]
    return re.findall(field_pattern, body, re.MULTILINE)


def main() -> int:
    rust = fields_between(
        RUST_CONTEXT.read_text(encoding="utf-8"),
        r"pub\s+struct\s+FfiContext\s*\{",
        r"^\s*pub\s+([a-zA-Z_][a-zA-Z0-9_]*)\s*:",
    )
    csharp = fields_between(
        CSHARP_CONTEXT.read_text(encoding="utf-8"),
        r"public\s+struct\s+FfiContext\s*\{",
        r"^\s*public\s+IntPtr\s+([a-zA-Z_][a-zA-Z0-9_]*)\s*;",
    )
    errors: list[str] = []
    rust_set = set(rust)
    print(f"Rust FfiContext: {len(rust)}")
    if len(rust_set) != len(rust):
        errors.append("Rust FfiContext 存在重复字段")
    if len(rust) != EXPECTED_FIELD_COUNT:
        errors.append(
            f"Rust FfiContext 字段数({len(rust)}) != 期望({EXPECTED_FIELD_COUNT})；"
            "新增/删除 FFI 字段请同步更新 check_ffi_contract.py 的 EXPECTED_FIELD_COUNT"
        )

    def check_fields(label: str, fields: list[str]) -> None:
        print(f"{label}: {len(fields)}")
        actual = set(fields)
        if len(fields) != len(actual):
            errors.append(f"{label} 存在重复字段")
        if rust_set - actual:
            errors.append(f"{label} 缺少字段: " + ", ".join(sorted(rust_set - actual)))
        if actual - rust_set:
            errors.append(f"{label} 多出字段: " + ", ".join(sorted(actual - rust_set)))

    check_fields("C# FfiContext", csharp)
    # C# 按内存顺序读取指针。仅比较集合无法发现相邻指针互换。
    for index, (expected, actual) in enumerate(zip(rust, csharp), start=1):
        if expected != actual:
            errors.append(f"第 {index} 个字段顺序不符，Rust 为 {expected}，C# 为 {actual}")
            break

    # Rust 按字段名初始化，装配顺序无需与声明顺序一致。
    for label, path in ASSEMBLIES.items():
        fields = fields_between(
            path.read_text(encoding="utf-8"),
            r"let\s+ffi_ctx\s*=\s*FfiContext\s*\{",
            r"^\s*([a-zA-Z_][a-zA-Z0-9_]*)\s*:(?!:)",
        )
        check_fields(label + " assembly", fields)

    if errors:
        print("\nFFI CONTRACT FAILED")
        for error in errors:
            print(" - " + error)
        return 1

    print("FFI contract OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
