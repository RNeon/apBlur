//! Minimal raw-dylib bindings to `lua5.1.dll`.
//!
//! IMPORTANT DUAL-VM SAFETY NOTE:
//! `Blur.exe` embeds a static copy of Lua 5.1 alongside `lua5.1.dll`. Calling `lua_newtable`
//! from `lua5.1.dll` would point the empty table's dummy node to `lua5.1.dll`'s `luaO_nilobject_`,
//! causing a crash if `Blur.exe` later resizes or frees that table.
//! Therefore, this module intentionally omits `lua_newtable` and exchanges ONLY primitives
//! (`nil`, `boolean`, `number`, `string`) and global C closures (`LUA_GLOBALSINDEX`).

use std::ffi::{c_char, c_double, c_int, c_void, CStr, CString};

pub type LuaState = c_void;
pub type LuaCFunction = unsafe extern "C" fn(l: *mut LuaState) -> c_int;

pub const LUA_GLOBALSINDEX: c_int = -10002;
pub const LUA_TBOOLEAN: c_int = 1;
pub const LUA_TNUMBER: c_int = 3;
pub const LUA_TSTRING: c_int = 4;

#[allow(dead_code)]
#[link(name = "lua5.1", kind = "raw-dylib")]
extern "C" {
    pub fn lua_gettop(l: *mut LuaState) -> c_int;
    pub fn lua_type(l: *mut LuaState, idx: c_int) -> c_int;
    pub fn lua_toboolean(l: *mut LuaState, idx: c_int) -> c_int;
    pub fn lua_tonumber(l: *mut LuaState, idx: c_int) -> c_double;
    pub fn lua_tolstring(l: *mut LuaState, idx: c_int, len: *mut usize) -> *const c_char;

    pub fn lua_pushnil(l: *mut LuaState);
    pub fn lua_pushboolean(l: *mut LuaState, b: c_int);
    pub fn lua_pushnumber(l: *mut LuaState, n: c_double);
    pub fn lua_pushlstring(l: *mut LuaState, s: *const c_char, len: usize);
    pub fn lua_pushcclosure(l: *mut LuaState, fn_ptr: LuaCFunction, n: c_int);
    pub fn lua_setfield(l: *mut LuaState, idx: c_int, k: *const c_char);
}

pub unsafe fn register_global_fn(l: *mut LuaState, name: &str, func: LuaCFunction) {
    if let Ok(cname) = CString::new(name) {
        lua_pushcclosure(l, func, 0);
        lua_setfield(l, LUA_GLOBALSINDEX, cname.as_ptr());
    }
}

pub unsafe fn push_str(l: *mut LuaState, s: &str) {
    lua_pushlstring(l, s.as_ptr() as *const c_char, s.len());
}

pub unsafe fn arg_string(l: *mut LuaState, idx: c_int) -> Option<String> {
    if lua_gettop(l) < idx || lua_type(l, idx) != LUA_TSTRING {
        return None;
    }
    let mut len: usize = 0;
    let ptr = lua_tolstring(l, idx, &mut len);
    if ptr.is_null() {
        return None;
    }
    let slice = std::slice::from_raw_parts(ptr as *const u8, len);
    Some(String::from_utf8_lossy(slice).into_owned())
}

pub unsafe fn arg_i32(l: *mut LuaState, idx: c_int) -> Option<i32> {
    if lua_gettop(l) < idx || lua_type(l, idx) != LUA_TNUMBER {
        return None;
    }
    Some(lua_tonumber(l, idx) as i32)
}

pub unsafe fn arg_bool(l: *mut LuaState, idx: c_int) -> Option<bool> {
    if lua_gettop(l) < idx {
        return None;
    }
    let t = lua_type(l, idx);
    if t == LUA_TBOOLEAN {
        Some(lua_toboolean(l, idx) != 0)
    } else if t == LUA_TNUMBER {
        Some(lua_tonumber(l, idx) != 0.0)
    } else {
        let _ = CStr::from_bytes_with_nul(b"\0");
        None
    }
}
