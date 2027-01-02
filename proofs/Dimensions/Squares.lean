import Init.Grind

/-!
Numbers whose sizes multiply have `1`, `2`, `4` or `8` parts, and two more than those are `3`, `4`, `6` and `10`: the dimensions a superstring can be written down in before it is made quantum
(Baez and Huerta 2009, section 2). With three more they are `4`, `5`, `7` and `11`, those of membranes (2010, section 1).

Proved here: that there are such numbers of two, four and eight parts, by the sums of squares themselves, for any commutative ring. That there are **no others** is Hurwitz's theorem, which is cited and not proved.
Nothing in Rust uses these.
-/

namespace Dimensions.Squares

open Lean.Grind

variable {α : Type} [CommRing α]

/-- The complex numbers. -/
theorem two (a b c d : α) : (a ^ 2 + b ^ 2) * (c ^ 2 + d ^ 2) = (a * c - b * d) ^ 2 + (a * d + b * c) ^ 2 := by
  grind

/-- The quaternions (Euler's four squares). -/
theorem four (a b c d w x y z : α) :
    (a ^ 2 + b ^ 2 + c ^ 2 + d ^ 2) * (w ^ 2 + x ^ 2 + y ^ 2 + z ^ 2) =
      (a * w - b * x - c * y - d * z) ^ 2 + (a * x + b * w + c * z - d * y) ^ 2 +
        (a * y - b * z + c * w + d * x) ^ 2 + (a * z + b * y - c * x + d * w) ^ 2 := by
  grind

/-- The octonions (Degen's eight squares), as pairs of quaternions. -/
theorem eight (a b c d e f g h p q r s t u v w : α) :
    (a ^ 2 + b ^ 2 + c ^ 2 + d ^ 2 + e ^ 2 + f ^ 2 + g ^ 2 + h ^ 2) * (p ^ 2 + q ^ 2 + r ^ 2 + s ^ 2 + t ^ 2 + u ^ 2 + v ^ 2 + w ^ 2) =
      (a * p - b * q - c * r - d * s - (t * e + u * f + v * g + w * h)) ^ 2 +
      (a * q + b * p + c * s - d * r - (t * f - u * e - v * h + w * g)) ^ 2 +
      (a * r - b * s + c * p + d * q - (t * g + u * h - v * e - w * f)) ^ 2 +
      (a * s + b * r - c * q + d * p - (t * h - u * g + v * f - w * e)) ^ 2 +
      (t * a - u * b - v * c - w * d + (e * p + f * q + g * r + h * s)) ^ 2 +
      (t * b + u * a + v * d - w * c + (-(e * q) + f * p - g * s + h * r)) ^ 2 +
      (t * c - u * d + v * a + w * b + (-(e * r) + f * s + g * p - h * q)) ^ 2 +
      (t * d + u * c - v * b + w * a + (-(e * s) - f * r + g * q + h * p)) ^ 2 := by
  grind

end Dimensions.Squares
