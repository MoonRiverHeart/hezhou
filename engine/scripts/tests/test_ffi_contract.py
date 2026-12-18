from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_ffi_contract as contract


class FfiContractTests(unittest.TestCase):
    def check(self, csharp, thunk=("a", "b")):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            rust, cs = root / "context.rs", root / "UI.cs"
            editor, demo = root / "bindings.rs", root / "demo.rs"
            rust.write_text("pub struct FfiContext {\npub a: A,\npub b: B,\n}")
            cs.write_text("public struct FfiContext {\n" +
                          "".join(f"public IntPtr {name};\n" for name in csharp) + "}")
            for path, fields in [(editor, ("b", "a")), (demo, thunk)]:
                path.write_text("let ffi_ctx = FfiContext {\n" +
                                "".join(f"{name}: api::{name},\n" for name in fields) + "};")

            with patch.multiple(contract, EXPECTED_FIELD_COUNT=2, RUST_CONTEXT=rust,
                                CSHARP_CONTEXT=cs, ASSEMBLIES={"Editor": editor, "Mono thunk": demo}):
                with redirect_stdout(StringIO()):
                    return contract.main()

    def test_order_matters_for_abi_but_not_named_rust_initializers(self):
        self.assertEqual(self.check(("a", "b")), 0)
        self.assertEqual(self.check(("b", "a")), 1)

    def test_duplicates_are_not_hidden_by_set_conversion(self):
        self.assertEqual(self.check(("a", "b", "b")), 1)

    def test_thunk_requires_all_fields_even_when_editor_has_them(self):
        self.assertEqual(self.check(("a", "b"), thunk=("a",)), 1)
