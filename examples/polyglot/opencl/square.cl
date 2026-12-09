__kernel void square_kernel(__global const float *in,
                            __global float *out,
                            const int n) {
    int i = get_global_id(0);
    if (i < n) out[i] = in[i] * in[i];
}
