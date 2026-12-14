/// Camera orientation; cardinal names describe the viewer location.
#[derive(Clone, Copy, Debug, Default)]
pub enum View {
    /// Diagonal view showing top and side faces.
    #[default]
    Isometric,
    /// View from above.
    Top,
    /// View from below.
    Bottom,
    /// View from north with Y-up vertical.
    North,
    /// View from south with Y-up vertical.
    South,
    /// View from east with Y-up vertical.
    East,
    /// View from west with Y-up vertical.
    West,
    Custom([[f64; 3]; 3]),
}

impl std::str::FromStr for View {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "isometric" => Ok(Self::Isometric),
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            "north" => Ok(Self::North),
            "south" => Ok(Self::South),
            "east" => Ok(Self::East),
            "west" => Ok(Self::West),
            _ => Err("view must be isometric, top, bottom, north, south, east, or west".into()),
        }
    }
}

impl View {
    pub fn angles(azimuth: f64, elevation: f64) -> crate::Result<Self> {
        if !azimuth.is_finite() || !(-90.0..=90.0).contains(&elevation) {
            return Err("Expected finite azimuth and elevation between -90 and 90 degrees".into());
        }
        let (s, c) = azimuth.to_radians().sin_cos();
        let (up, horizontal) = elevation.to_radians().sin_cos();
        Ok(Self::Custom([
            [c, 0., -s],
            [s * up, -horizontal, c * up],
            [s * horizontal, up, c * horizontal],
        ]))
    }

    fn basis(self) -> [[f64; 3]; 3] {
        match self {
            Self::Custom(basis) => basis,
            Self::Isometric => {
                let a = 1. / 2f64.sqrt();
                let b = 1. / 6f64.sqrt();
                let c = 1. / 3f64.sqrt();
                [[a, 0., -a], [b, -2. * b, b], [c; 3]]
            }
            Self::Top => [[1., 0., 0.], [0., 0., 1.], [0., 1., 0.]],
            Self::Bottom => [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
            Self::North => [[-1., 0., 0.], [0., -1., 0.], [0., 0., -1.]],
            Self::South => [[1., 0., 0.], [0., -1., 0.], [0., 0., 1.]],
            Self::East => [[0., 0., -1.], [0., -1., 0.], [1., 0., 0.]],
            Self::West => [[0., 0., 1.], [0., -1., 0.], [-1., 0., 0.]],
        }
    }

    pub(crate) fn project(self, position: [f64; 3]) -> [f64; 3] {
        self.basis()
            .map(|row| row.into_iter().zip(position).map(|(a, b)| a * b).sum())
    }

    pub(crate) fn unproject(self, position: [f64; 3]) -> [f64; 3] {
        let basis = self.basis();
        std::array::from_fn(|axis| (0..3).map(|i| basis[i][axis] * position[i]).sum())
    }
}
