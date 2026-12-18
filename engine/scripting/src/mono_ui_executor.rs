use crate::error::ScriptError;
use crate::script_manager::ScriptManager;
use crate::value_bridge::ScriptValue;

pub struct MonoUIExecutor {
    manager: ScriptManager,
    assembly_name: String,
    dll_path: String,
}

impl MonoUIExecutor {
    pub fn new(dll_path: &str) -> Result<Self, ScriptError> {
        let mut manager = ScriptManager::new()?;
        let assembly_name = manager.load_script(dll_path)?;

        Ok(Self {
            manager,
            assembly_name,
            dll_path: dll_path.to_string(),
        })
    }

    pub fn call_static_void(
        &self,
        class_name: &str,
        method_name: &str,
        args: &[ScriptValue],
    ) -> Result<(), ScriptError> {
        self.call_static_void_namespace("", class_name, method_name, args)
    }

    pub fn call_static_void_namespace(
        &self,
        namespace: &str,
        class_name: &str,
        method_name: &str,
        args: &[ScriptValue],
    ) -> Result<(), ScriptError> {
        let _result = self.manager.execute(
            &self.assembly_name,
            namespace,
            class_name,
            method_name,
            args.first().and_then(|a| {
                if a.type_tag == 2 {
                    Some(a.float_value)
                } else {
                    None
                }
            }),
            args.len() as i32,
        )?;

        Ok(())
    }

    /// Invoke a no-argument command that reports success or failure as Int32.
    pub fn call_static_status(
        &self,
        namespace: &str,
        class_name: &str,
        method_name: &str,
    ) -> Result<i32, ScriptError> {
        self.manager
            .execute(&self.assembly_name, namespace, class_name, method_name, None, 0)?
            .get_int()
            .ok_or_else(|| ScriptError::InvokeFailed(format!("{method_name} must return Int32")))
    }

    pub fn call_static_with_ptr(
        &self,
        class_name: &str,
        method_name: &str,
        ptr_arg: usize,
    ) -> Result<(), ScriptError> {
        self.manager.execute_with_ptr(
            &self.assembly_name,
            "",
            class_name,
            method_name,
            ptr_arg,
            1,
        )
    }

    pub fn call_static_with_ptr_namespace(
        &self,
        namespace: &str,
        class_name: &str,
        method_name: &str,
        ptr_arg: usize,
    ) -> Result<(), ScriptError> {
        self.manager.execute_with_ptr(
            &self.assembly_name,
            namespace,
            class_name,
            method_name,
            ptr_arg,
            1,
        )
    }

    pub fn call_static_with_args(
        &self,
        class_name: &str,
        method_name: &str,
        int_args: &[i64],
        float_args: &[f32],
    ) -> Result<ScriptValue, ScriptError> {
        let arg_float = float_args.first().copied();
        let param_count = int_args.len() as i32 + float_args.len() as i32;

        self.manager.execute(
            &self.assembly_name,
            "",
            class_name,
            method_name,
            arg_float,
            param_count,
        )
    }

    pub fn reload(&mut self) -> Result<(), ScriptError> {
        self.reload_from(&self.dll_path.clone())
    }

    /// Installed editors start from the packaged DLL. A successful live
    /// build can switch subsequent reloads to a writable output location.
    pub fn reload_from(&mut self, dll_path: &str) -> Result<(), ScriptError> {
        self.assembly_name = self.manager.reload(dll_path)?;
        self.dll_path = dll_path.to_owned();
        Ok(())
    }

    pub fn shutdown(&mut self) {
        self.manager.shutdown();
    }

    /// 卸载当前assembly但保留domain — 用于hot reload
    /// shutdown()会清除domain导致reload失败(NotInitialized)
    /// 此方法只卸载assembly和callbacks，domain保持活跃供reload使用
    pub fn unload_current(&mut self) {
        if !self.assembly_name.is_empty() {
            self.manager.unload(&self.assembly_name);
            self.assembly_name.clear();
        }
    }
}
