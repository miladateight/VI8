-- VI8: lights on the keyboard, a script for VISE (put it into the folder "scripts" beside VI8). At the wheel:
--   Q = turn signal left, E = right; the same key again switches it off, the other one changes sides
--   T = high beam on and off
-- With VI8's own keyboard set SignalLeft and SignalRight to Q and E as well (Settings, Controls): they then press nothing
-- else in a car. With JF PC Native Controls, which has turn signals of its own, set SIGNALS to false.

local SIGNALS = true
local LEFT_KEY = "Q"
local RIGHT_KEY = "E"
local HIGH_BEAM_KEY = "T"

local side: string? = nil -- "left", "right" or nil for off
local beam = false
local car: string? = nil -- the vehicle the lights are on

local function call(name: string, signature: string, ...: any): any
    local ok, result = pcall(vise.native.call, name, signature, ...)
    return if ok then result else nil
end

local function signal(vehicle: string, on: string?)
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
    local left = SIGNALS and vise.input.just_pressed(LEFT_KEY)
    local right = SIGNALS and vise.input.just_pressed(RIGHT_KEY)
    local high = vise.input.just_pressed(HIGH_BEAM_KEY)
    if side == nil and not beam and not left and not right and not high then
        return
    end
    local vehicle = driven()
    if vehicle ~= car then
        if (side ~= nil or beam) and valid(car) then
            if side ~= nil then
                signal(car :: string, nil)
            end
            if beam then
                call("VEHICLE::SET_VEHICLE_FULLBEAM", "h,b->", car, false)
            end
        end
        side = nil
        beam = false
        car = vehicle
    end
    if vehicle == nil then
        return
    end
    if left then
        side = if side == "left" then nil else "left"
    elseif right then
        side = if side == "right" then nil else "right"
    end
    if left or right or side ~= nil then
        signal(vehicle, side)
    end
    if high then
        beam = not beam
        call("VEHICLE::SET_VEHICLE_FULLBEAM", "h,b->", vehicle, beam)
    end
end)

vise.log("vi8_vehicle_lights: ready" .. (if SIGNALS then " (" .. LEFT_KEY .. " / " .. RIGHT_KEY .. " signals, " else " (") .. HIGH_BEAM_KEY .. " high beam)")
