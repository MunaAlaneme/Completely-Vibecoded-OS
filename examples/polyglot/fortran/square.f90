function fortran_square(x) result(y) bind(C, name="fortran_square")
    use, intrinsic :: iso_c_binding, only: c_double
    real(c_double), value, intent(in) :: x
    real(c_double) :: y
    y = x * x
end function fortran_square
