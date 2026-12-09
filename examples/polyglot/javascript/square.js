export function square(x) { return x * x; }
if (import.meta.url === `file://${process.argv[1]}`) console.log(square(3));
