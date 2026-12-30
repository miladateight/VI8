-- VI8: turn signals for keyboard drivers, a script for VISE (put it into the folder "scripts" beside VI8).
-- At the wheel: Q = left, E = right. The same key again switches the light off, the other one changes sides.
-- Set SignalLeft and SignalRight to the same keys in VI8 (Settings, Controls): they then press nothing else in a car.

local LEFT_KEY = "Q"
local RIGHT_KEY = "E"

local side: string? = nil -- "left", "right" or nil for off
local car: string? = nil -- the vehicle the lights are on

local function call(name: string, signature: string, ...: any): any
    local ok, result = pcall(vise.native.call, name, signature, ...)
    return if ok then result else nil
end

local function lights(vehicle: string, on: string?)
    call("VEHICLE::SET_VEHICLE_INDICATOR_LIGHTS", "h,b,b->", vehicle, true, on == "left")
    call("VEHICLE::SET_VEHICLE_INDICATOR_LIGHTS", "h,b,b->", vehicle, false, on == "right")
end

local function valid(entity: any): boolean
    return entity ~= nil and vise.native.handle_valid(entity) and call("ENTITY::DOES_ENTITY_EXIST", "h->b", entity) == true
end

-- The vehicle the player drives, not one they ride in.
local function driven(): string?
    local ped = call("PLAYER::GET_PLAYER_PED", "i32->h", 0)
    if not valid(ped) or call("PED::IS_PED_SITTING_IN_ANY_VEHICLE", "h->b", ped) ~= true then
        return nil
    end
    local vehicle = call("PED::GET_VEHICLE_PED_IS_USING", "h,b->h", ped, false)
    if not valid(vehicle) or call("VEHICLE::GET_DRIVER_OF_VEHICLE", "h->h", vehicle) ~= ped then
        return nil
    end
    return vehicle
end

vise.on_tick(function()
    if not vise.native.available() then
        return
    end
    local left, right = vise.input.just_pressed(LEFT_KEY), vise.input.just_pressed(RIGHT_KEY)
    if side == nil and not left and not right then
        return
    end
    local vehicle = driven()
    if side ~= nil and vehicle ~= car then
        if valid(car) then
            lights(car :: string, nil)
        end
        side = nil
    end
    car = vehicle
    if vehicle == nil then
        return
    end
    if left then
        side = if side == "left" then nil else "left"
    elseif right then
        side = if side == "right" then nil else "right"
    end
    if left or right or side ~= nil then
        lights(vehicle, side)
    end
end)

vise.log("vi8_turn_signals: ready (" .. LEFT_KEY .. " left, " .. RIGHT_KEY .. " right)")
