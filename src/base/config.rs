/// 编译器配置
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub optimize_level: OptLevel,
    pub warnings: Vec<WarningType>,
    pub target: Target,
    pub verbose: bool,
    pub dump_ast: bool,
    pub dump_ir: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub enum OptLevel {
    O0, // 无优化
    O1, // 基本优化
    O2, // 标准优化
    O3, // 激进优化
    Os, // 优化大小
}

impl OptLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            OptLevel::O0 => "O0",
            OptLevel::O1 => "O1",
            OptLevel::O2 => "O2",
            OptLevel::O3 => "O3",
            OptLevel::Os => "Os",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "O0" => Some(OptLevel::O0),
            "O1" => Some(OptLevel::O1),
            "O2" => Some(OptLevel::O2),
            "O3" => Some(OptLevel::O3),
            "Os" => Some(OptLevel::Os),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Simulation,   // 仿真
    Synthesis,    // 综合
    Verification, // 验证
}

impl Target {
    pub fn as_str(&self) -> &'static str {
        match self {
            Target::Simulation => "simulation",
            Target::Synthesis => "synthesis",
            Target::Verification => "verification",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WarningType {
    Unused,
    Deprecated,
    Style,
    Uninitialized,
    Implicit,
}

impl Config {
    pub fn new() -> Self {
        Self {
            optimize_level: OptLevel::O0,
            warnings: Vec::new(),
            target: Target::Simulation,
            verbose: false,
            dump_ast: false,
            dump_ir: false,
        }
    }

    pub fn with_optimization(mut self, level: OptLevel) -> Self {
        self.optimize_level = level;
        self
    }

    pub fn with_target(mut self, target: Target) -> Self {
        self.target = target;
        self
    }

    pub fn with_verbose(mut self, verbose: bool) -> Self {
        self.verbose = verbose;
        self
    }

    pub fn enable_warning(&mut self, warning: WarningType) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    pub fn disable_warning(&mut self, warning: WarningType) {
        self.warnings.retain(|w| w != &warning);
    }

    pub fn is_warning_enabled(&self, warning: WarningType) -> bool {
        self.warnings.contains(&warning)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_config() {
        let config = Config::new();
        assert_eq!(config.optimize_level, OptLevel::O0);
        assert_eq!(config.target, Target::Simulation);
        assert!(!config.verbose);
        assert!(!config.dump_ast);
        assert!(!config.dump_ir);
        assert!(config.warnings.is_empty());
    }

    #[test]
    fn test_with_optimization() {
        let config = Config::new().with_optimization(OptLevel::O3);
        assert_eq!(config.optimize_level, OptLevel::O3);
    }

    #[test]
    fn test_with_target() {
        let config = Config::new().with_target(Target::Synthesis);
        assert_eq!(config.target, Target::Synthesis);
    }

    #[test]
    fn test_with_verbose() {
        let config = Config::new().with_verbose(true);
        assert!(config.verbose);
    }

    #[test]
    fn test_enable_warning() {
        let mut config = Config::new();
        config.enable_warning(WarningType::Unused);
        assert!(config.is_warning_enabled(WarningType::Unused));
    }

    #[test]
    fn test_disable_warning() {
        let mut config = Config::new();
        config.enable_warning(WarningType::Unused);
        assert!(config.is_warning_enabled(WarningType::Unused));

        config.disable_warning(WarningType::Unused);
        assert!(!config.is_warning_enabled(WarningType::Unused));
    }

    #[test]
    fn test_opt_level_from_str() {
        assert_eq!(OptLevel::from_str("O0"), Some(OptLevel::O0));
        assert_eq!(OptLevel::from_str("O1"), Some(OptLevel::O1));
        assert_eq!(OptLevel::from_str("O2"), Some(OptLevel::O2));
        assert_eq!(OptLevel::from_str("O3"), Some(OptLevel::O3));
        assert_eq!(OptLevel::from_str("Os"), Some(OptLevel::Os));
        assert_eq!(OptLevel::from_str("invalid"), None);
    }

    #[test]
    fn test_target_as_str() {
        assert_eq!(Target::Simulation.as_str(), "simulation");
        assert_eq!(Target::Synthesis.as_str(), "synthesis");
        assert_eq!(Target::Verification.as_str(), "verification");
    }
}
