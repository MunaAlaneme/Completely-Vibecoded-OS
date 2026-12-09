#include <cstdio>
#include <cuda_runtime.h>

__global__ void square_kernel(const float* in, float* out, int n) {
    int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i < n) out[i] = in[i] * in[i];
}

extern "C" int cuda_square(const float* host_in, float* host_out, int n) {
    float *dev_in = nullptr, *dev_out = nullptr;
    if (cudaMalloc(&dev_in, n * sizeof(float)) != cudaSuccess) return 1;
    if (cudaMalloc(&dev_out, n * sizeof(float)) != cudaSuccess) { cudaFree(dev_in); return 2; }
    cudaMemcpy(dev_in, host_in, n * sizeof(float), cudaMemcpyHostToDevice);
    int threads = 256;
    int blocks = (n + threads - 1) / threads;
    square_kernel<<<blocks, threads>>>(dev_in, dev_out, n);
    cudaDeviceSynchronize();
    cudaMemcpy(host_out, dev_out, n * sizeof(float), cudaMemcpyDeviceToHost);
    cudaFree(dev_in); cudaFree(dev_out);
    return cudaGetLastError() == cudaSuccess ? 0 : 3;
}

int main() { float a[3] = {1.f, 2.f, 3.f}, b[3] = {0}; if (cuda_square(a, b, 3)) return 1; printf("%g %g %g\n", b[0], b[1], b[2]); }
