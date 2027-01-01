// Keep native and experimental empty-scene variants from the same source.
#ifdef LARP_NO_RAY_TRACING
#include "../nomesh-variants/no-ray/no_ray_query.hlsli"
#define LARP_DS_SCENE(name, slot) LARP_RAY_SCENE(name, slot)
#define LARP_DS_QUERY(flags) LARP_RAY_QUERY(flags)
#else
#define LARP_DS_SCENE(name, slot) RaytracingAccelerationStructure name : register(slot, space1)
#define LARP_DS_QUERY(flags) RayQuery<flags>
#endif
