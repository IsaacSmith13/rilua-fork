//! A function that continues after a yielding call keeps its locals when it then calls a metamethod.
use rilua::{Lua, LuaApiMut, LuaResult};

const CONTINUE_AFTER_YIELD: &str = r#"
local object = setmetatable({}, {__index = function(t, key)
	local scratch, more = {}, {}
	return function(self) return self end
end})
local function checkpoint(yields) if yields then coroutine.yield() end end
local function build(self, yields)
	checkpoint(yields)
	local a, b
	local got = self:Method()
	return got == self, a, b
end
for _, yields in ipairs({false, true}) do
	local co = coroutine.create(build)
	local r = {coroutine.resume(co, object, yields)}
	if yields then r = {coroutine.resume(co)} end
	assert(r[1] and r[2], "self lost, yields=" .. tostring(yields))
	assert(r[3] == nil and r[4] == nil, "unset locals overwritten, yields=" .. tostring(yields))
end
"#;

#[test]
fn caller_keeps_its_locals_after_a_yielding_call_returns() -> LuaResult<()> {
    let mut lua = Lua::new()?;
    let function = lua.load(CONTINUE_AFTER_YIELD)?;
    lua.call_function(&function, &[])?;
    Ok(())
}
