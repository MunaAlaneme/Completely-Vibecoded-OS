#include <iostream>
extern "C" double cpp_square(double x) { return x * x; }
int main() { std::cout << cpp_square(3.0) << "\n"; }
