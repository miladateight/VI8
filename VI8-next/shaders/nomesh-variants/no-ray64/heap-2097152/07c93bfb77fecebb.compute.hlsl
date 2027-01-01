// One physical wave, two logical Wave32s sharing the original group LDS.
// Evaluate both masked reductions before selecting the calling half.
uint half_base() { return WaveGetLaneIndex() & 32u; }
uint4 ballot32(bool pred) {
    uint4 bits = WaveActiveBallot(pred);
    return uint4(half_base() == 0 ? bits.x : bits.y, 0, 0, 0);
}
uint first32(uint v) {
    uint lane = firstbitlow(ballot32(true).x);
    return WaveReadLaneAt(v, half_base() + lane);
}
uint min32(uint v) {
    bool lo = half_base() == 0;
    uint a = WaveActiveMin(lo ? v : 0xffffffffu);
    uint b = WaveActiveMin(lo ? 0xffffffffu : v);
    return lo ? a : b;
}
float min32(float v) {
    bool lo = half_base() == 0;
    float a = WaveActiveMin(lo ? v : asfloat(0x7f800000u));
    float b = WaveActiveMin(lo ? asfloat(0x7f800000u) : v);
    return lo ? a : b;
}
float sum32(float v) {
    bool lo = half_base() == 0;
    float a = WaveActiveSum(lo ? v : 0.0);
    float b = WaveActiveSum(lo ? 0.0 : v);
    return lo ? a : b;
}
// Full-tile statistics/votes in 0.9.2 require two separate half-wave
// reductions and one write per logical wave, even on a physical Wave64.
uint max32(uint v) {
    bool lo = half_base() == 0;
    uint a = WaveActiveMax(lo ? v : 0u);
    uint b = WaveActiveMax(lo ? 0u : v);
    return lo ? a : b;
}
float2 sum32(float2 v) {
    bool lo = half_base() == 0;
    float2 a = WaveActiveSum(lo ? v : float2(0.0, 0.0));
    float2 b = WaveActiveSum(lo ? float2(0.0, 0.0) : v);
    return lo ? a : b;
}
bool any32(bool v) { return ballot32(v).x != 0u; }
bool is_first32() {
    return (WaveGetLaneIndex() & 31u) == firstbitlow(ballot32(true).x);
}
#define WaveSize(n) WaveSize(64)
#define WaveGetLaneIndex() (WaveGetLaneIndex() & 31u)
#define WaveReadLaneAt(v, lane) WaveReadLaneAt((v), half_base() + ((lane) & 31u))
#define WaveReadLaneFirst first32
#define WaveActiveBallot ballot32
#define WaveActiveMin min32
#define WaveActiveSum sum32
#define WaveActiveMax max32
#define WaveActiveAnyTrue any32
#define WaveIsFirstLane is_first32
#include "../../no-ray/heap-2097152/07c93bfb77fecebb.compute.hlsl"
