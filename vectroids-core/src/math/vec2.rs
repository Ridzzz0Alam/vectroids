use std::{
    fmt,
    marker::PhantomData,
    ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign},
};

/// Model space for shape vertices centred on `(0, 0)`.
pub enum Local {}
/// Game-world space, where `y` grows upward and edges wrap.
pub enum World {}
/// Renderer space, such as Braille dots or SVG user units.
pub enum Screen {}

/// A two-dimensional vector tagged with its coordinate unit.
///
/// Arithmetic between different coordinate units is rejected at compile time:
///
/// ```compile_fail
/// use vectroids_core::{Screen, Vec2, World};
///
/// let world = Vec2::<World>::new(1.0, 1.0);
/// let screen = Vec2::<Screen>::new(1.0, 1.0);
/// let _ = world + screen;
/// ```
pub struct Vec2<U> {
    /// Horizontal component.
    pub x: f32,
    /// Vertical component.
    pub y: f32,
    _unit: PhantomData<U>,
}

/// A two-dimensional point tagged with its coordinate unit.
pub type Point<U> = Vec2<U>;

impl<U> Vec2<U> {
    /// Creates a vector from its horizontal and vertical components.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            _unit: PhantomData,
        }
    }

    /// Returns the vector's Euclidean length.
    #[must_use]
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    /// Returns a unit-length vector, or zero when this vector is zero.
    #[must_use]
    pub fn normalized(self) -> Self {
        let length = self.length();
        if length == 0.0 {
            self
        } else {
            Self::new(self.x / length, self.y / length)
        }
    }

    /// Rotates the vector counter-clockwise by `radians`.
    #[must_use]
    pub fn rotated(self, radians: f32) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self::new(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }

    /// Returns the dot product of two vectors in the same coordinate unit.
    #[must_use]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// Creates a unit vector, where zero points up and positive angles turn counter-clockwise.
    #[must_use]
    pub fn from_angle(radians: f32) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self::new(-sin, cos)
    }
}

impl<U> Clone for Vec2<U> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<U> Copy for Vec2<U> {}

impl<U> fmt::Debug for Vec2<U> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Vec2")
            .field("x", &self.x)
            .field("y", &self.y)
            .finish()
    }
}

impl<U> PartialEq for Vec2<U> {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y
    }
}

impl<U> Add for Vec2<U> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl<U> AddAssign for Vec2<U> {
    fn add_assign(&mut self, other: Self) {
        self.x += other.x;
        self.y += other.y;
    }
}

impl<U> Sub for Vec2<U> {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl<U> SubAssign for Vec2<U> {
    fn sub_assign(&mut self, other: Self) {
        self.x -= other.x;
        self.y -= other.y;
    }
}

impl<U> Neg for Vec2<U> {
    type Output = Self;

    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

impl<U> Mul<f32> for Vec2<U> {
    type Output = Self;

    fn mul(self, scalar: f32) -> Self {
        Self::new(self.x * scalar, self.y * scalar)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-5,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn rotation_is_counter_clockwise() {
        let rotated = Vec2::<World>::new(1.0, 0.0).rotated(FRAC_PI_2);

        assert_close(rotated.x, 0.0);
        assert_close(rotated.y, 1.0);
    }

    #[test]
    fn length_and_normalisation_handle_nonzero_and_zero_vectors() {
        let vector = Vec2::<Local>::new(3.0, 4.0);

        assert_close(vector.length(), 5.0);
        assert_close(vector.normalized().length(), 1.0);
        assert_eq!(
            Vec2::<Local>::new(0.0, 0.0).normalized(),
            Vec2::new(0.0, 0.0)
        );
    }

    #[test]
    fn angle_zero_points_up_and_positive_angles_point_left() {
        let up = Vec2::<Local>::from_angle(0.0);
        let left = Vec2::<Local>::from_angle(FRAC_PI_2);

        assert_eq!(up, Vec2::new(0.0, 1.0));
        assert_close(left.x, -1.0);
        assert_close(left.y, 0.0);
    }

    #[test]
    fn arithmetic_uses_matching_components() {
        let a = Vec2::<World>::new(4.0, -2.0);
        let b = Vec2::new(3.0, 5.0);

        assert_eq!(a + b, Vec2::new(7.0, 3.0));
        assert_eq!(a - b, Vec2::new(1.0, -7.0));
        assert_eq!(-a, Vec2::new(-4.0, 2.0));
        assert_eq!(a * 2.0, Vec2::new(8.0, -4.0));
        assert_close(a.dot(b), 2.0);

        let mut assigned = a;
        assigned += b;
        assert_eq!(assigned, Vec2::new(7.0, 3.0));
        assigned -= b;
        assert_eq!(assigned, a);
    }

    #[test]
    fn vector_is_copy_even_when_its_unit_is_not_copy() {
        fn assert_copy<T: Copy>() {}

        assert_copy::<Vec2<Local>>();
        let original = Vec2::<Local>::new(1.0, 2.0);
        let copied = original;
        assert_eq!(original, copied);
    }
}
