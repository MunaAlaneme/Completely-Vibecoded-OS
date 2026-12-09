#include <metal_stdlib>
using namespace metal;

kernel void square_kernel(device const float* in [[buffer(0)]],
                          device float* out [[buffer(1)]],
                          uint i [[thread_position_in_grid]]) {
    out[i] = in[i] * in[i];
}
