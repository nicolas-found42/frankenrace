//! Native Lua 5.4 runtime via `mlua` executing `languages/lua/marshal.lua` verbatim.

pub struct LuaMarshal {
    lua: mlua::Lua,
    func_key: mlua::RegistryKey,
}

impl LuaMarshal {
    pub fn new(source: &str) -> Result<Self, String> {
        let lua = mlua::Lua::new();
        let func: mlua::Function = lua
            .load(source)
            .eval()
            .map_err(|e| format!("Lua marshal load failed: {e}"))?;
        let func_key = lua
            .create_registry_value(func)
            .map_err(|e| format!("Lua registry failed: {e}"))?;
        Ok(Self { lua, func_key })
    }

    pub fn evaluate(&self, water: f64, blocked: bool, previous: i32) -> Result<i32, String> {
        let func: mlua::Function = self
            .lua
            .registry_value(&self.func_key)
            .map_err(|e| e.to_string())?;
        func.call::<i32>((water, blocked, previous))
            .map_err(|e| format!("Lua marshal call failed: {e}"))
    }
}
