# Cubic curves and the sum of points

## Not done yet

All of it: there is no code for it so far. What was settled, for whoever goes on:

- **Objects**: the cubic through nine points; `y² = x³ + ax + b` by its two numbers; the sum of two points on a cubic; the multiple of a point. They are needed in Euclid, the projective, the finite and the tropical plane, so the first three need an `ObjectKind` of their own and not a `Built`. For the curve through nine points a point on it has to be chosen as zero; for the other one zero is the point at infinity.
- **The sum**, for a form `F` of degree 3 and points as triples: the third point of the chord is `B P − A Q` with `A = ∇F(P) · Q` and `B = ∇F(Q) · P`; of the tangent at `P`, with another point `T` on it, it is `F(T) P − (∇F(T) · P) T`. With `P ∗ Q` for that point and zero `O`, `P + Q = (P ∗ Q) ∗ O` and `−P = (O ∗ O) ∗ P`. This holds for real numbers and mod `p` alike.
- **Through nine points**: the one solution of nine equations for ten numbers, by elimination; none when there is more than one.
- **Euclid**: in `region.rs` the curve can be an equation like an `Implicit` (`side`, `is_bent_equation`), which gives its drawing and the points held on it.
- **Tropical**: `Poly::through` in `planes/tropical/poly.rs` already gives the cubic through nine places, and is tested. It is not an object yet.
- **Tests**: the sum is commutative and associative, Hasse's bound mod `p`, and every cubic through eight of the nine meetings of two cubics goes through the ninth.
