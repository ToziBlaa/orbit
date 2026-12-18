//! Niveau de batterie des portables, lu auprès du système (aucune dépendance en plus).
//! Sur un PC fixe, il n'y a pas de batterie : `read()` renvoie `None` et rien ne s'affiche.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    /// Niveau de charge, de 0 à 100
    pub percent: u8,
    /// La batterie est en train de se recharger
    pub charging: bool,
    /// Le chargeur est branché (même quand la batterie est pleine)
    pub plugged: bool,
}

/// Batterie du système, ou `None` s'il n'y en a pas (PC fixe) ou si on ne peut pas la lire.
pub fn read() -> Option<Battery> {
    imp::read()
}

// ---------------------------------------------------------------- lectures communes (testées sur tous les systèmes)

/// Interprète l'état d'alimentation de Windows (GetSystemPowerStatus).
#[allow(dead_code)]
pub(crate) fn from_windows(ac_line: u8, battery_flag: u8, percent: u8) -> Option<Battery> {
    // 128 : pas de batterie ; 255 : état inconnu ; 255 en pourcentage : inconnu
    if battery_flag == 255 || battery_flag & 128 != 0 || percent > 100 {
        return None;
    }
    Some(Battery { percent, charging: battery_flag & 8 != 0, plugged: ac_line == 1 })
}

/// Lit un dossier `/sys/class/power_supply` (Linux) : premier élément de type « Battery ».
#[allow(dead_code)]
pub(crate) fn from_sysfs(dir: &Path) -> Option<Battery> {
    let mut names: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
    names.sort();
    for p in names {
        let kind = std::fs::read_to_string(p.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let percent: u32 = match std::fs::read_to_string(p.join("capacity")).ok().and_then(|s| s.trim().parse().ok()) {
            Some(v) => v,
            None => continue,
        };
        let status = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        let status = status.trim();
        return Some(Battery {
            percent: percent.min(100) as u8,
            charging: status == "Charging",
            plugged: matches!(status, "Charging" | "Full" | "Not charging"),
        });
    }
    None
}

/// Interprète la sortie de `pmset -g batt` (macOS).
#[allow(dead_code)]
pub(crate) fn from_pmset(text: &str) -> Option<Battery> {
    if !text.contains("InternalBattery") {
        return None;
    }
    let pct_end = text.find('%')?;
    let digits: String = text[..pct_end].chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
    let percent: u32 = digits.parse().ok()?;
    let lower = text.to_lowercase();
    // « discharging » contient « charging » : on regarde le mot entier
    let charging = lower.split(|c: char| !c.is_alphabetic()).any(|w| w == "charging");
    let plugged = lower.contains("ac power");
    Some(Battery { percent: percent.min(100) as u8, charging, plugged })
}

// ---------------------------------------------------------------- selon le système

#[cfg(windows)]
mod imp {
    use super::{from_windows, Battery};

    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }

    pub fn read() -> Option<Battery> {
        let mut s = SystemPowerStatus { ac_line_status: 0, battery_flag: 0, battery_life_percent: 0, system_status_flag: 0, battery_life_time: 0, battery_full_life_time: 0 };
        // SAFETY : on passe un pointeur vers une structure valide, de la taille attendue par Windows
        if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
            return None;
        }
        from_windows(s.ac_line_status, s.battery_flag, s.battery_life_percent)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{from_sysfs, Battery};
    pub fn read() -> Option<Battery> {
        from_sysfs(std::path::Path::new("/sys/class/power_supply"))
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{from_pmset, Battery};
    pub fn read() -> Option<Battery> {
        let out = std::process::Command::new("pmset").args(["-g", "batt"]).output().ok()?;
        from_pmset(&String::from_utf8_lossy(&out.stdout))
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod imp {
    use super::Battery;
    pub fn read() -> Option<Battery> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_lit_charge_et_absence_de_batterie() {
        assert_eq!(from_windows(1, 9, 80), Some(Battery { percent: 80, charging: true, plugged: true }));
        assert_eq!(from_windows(0, 0, 42), Some(Battery { percent: 42, charging: false, plugged: false }));
        assert_eq!(from_windows(1, 0, 100), Some(Battery { percent: 100, charging: false, plugged: true }));
        assert_eq!(from_windows(1, 128, 255), None, "PC fixe : pas de batterie");
        assert_eq!(from_windows(0, 255, 255), None, "état inconnu");
    }

    #[test]
    fn macos_lit_la_sortie_de_pmset() {
        let on_ac = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=4653155)\t85%; charging; 1:05 remaining present: true\n";
        assert_eq!(from_pmset(on_ac), Some(Battery { percent: 85, charging: true, plugged: true }));
        let on_bat = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=4653155)\t37%; discharging; 2:10 remaining present: true\n";
        assert_eq!(from_pmset(on_bat), Some(Battery { percent: 37, charging: false, plugged: false }));
        let full = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining present: true\n";
        assert_eq!(from_pmset(full), Some(Battery { percent: 100, charging: false, plugged: true }));
        assert_eq!(from_pmset("Now drawing from 'AC Power'\n"), None, "Mac de bureau");
    }

    #[test]
    fn linux_lit_le_dossier_power_supply() {
        let base = std::env::temp_dir().join(format!("orbit-batt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let w = |rel: &str, text: &str| {
            let p = base.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        // un chargeur et une batterie : seule la batterie compte
        w("AC/type", "Mains\n");
        w("AC/online", "1\n");
        w("BAT0/type", "Battery\n");
        w("BAT0/capacity", "63\n");
        w("BAT0/status", "Charging\n");
        assert_eq!(from_sysfs(&base), Some(Battery { percent: 63, charging: true, plugged: true }));
        w("BAT0/status", "Discharging\n");
        assert_eq!(from_sysfs(&base), Some(Battery { percent: 63, charging: false, plugged: false }));
        w("BAT0/status", "Full\n");
        w("BAT0/capacity", "100\n");
        assert_eq!(from_sysfs(&base), Some(Battery { percent: 100, charging: false, plugged: true }));
        // PC fixe : seulement un chargeur
        let desktop = std::env::temp_dir().join(format!("orbit-batt-fixe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&desktop);
        std::fs::create_dir_all(desktop.join("AC")).unwrap();
        std::fs::write(desktop.join("AC/type"), "Mains\n").unwrap();
        assert_eq!(from_sysfs(&desktop), None);
        assert_eq!(from_sysfs(&base.join("absent")), None);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&desktop);
    }
}
