//! Окно Tally на Slint: боковая панель (стандартные списки, области,
//! проекты), список задач, отметка выполнения, отмена и повтор.
//!
//! * [`view`] – строки боковой панели и списка из снимка базы (правила
//!   списков – `tally-core`, как у `tally list`);
//! * [`controller`] – состояние окна и решения по нажатиям;
//! * [`keys`] – сочетания клавиш;
//! * [`backend`] – поток – владелец базы и канал к нему;
//! * [`strings`] – все строки интерфейса;
//! * [`bind`] – перенос всего этого в окно Slint (`ui/*.slint`).

pub mod backend;
pub mod bind;
pub mod controller;
pub mod keys;
pub mod strings;
pub mod taskbar;
pub mod view;

/// Код, сгенерированный Slint; в нём есть `unwrap()` и `todo!()`, поэтому
/// линт отключён только здесь.
#[allow(clippy::unwrap_used, clippy::todo)]
pub mod ui {
    slint::include_modules!();
}

#[cfg(not(any(feature = "femtovg", feature = "skia")))]
compile_error!("включите фичу `skia` или `femtovg`");

/// Рендерер по умолчанию. Обычная сборка – Skia на видеокарте. Фича
/// `portable` вместе со Skia – `skia-software`, без D3D12, Vulkan и OpenGL.
/// Сборка только с femtovg рисует через OpenGL и с `portable`, и без неё.
pub const DEFAULT_RENDERER: &str = if cfg!(all(feature = "portable", feature = "skia")) {
    "skia-software"
} else if cfg!(feature = "skia") {
    "skia"
} else {
    "femtovg"
};

/// Переменная, которая подменяет рендерер этого запуска, например `skia`.
/// Пустая – как незаданная.
pub const RENDERER_VAR: &str = "TALLY_RENDERER";

/// Рендерер этого запуска: [`RENDERER_VAR`], иначе [`DEFAULT_RENDERER`].
pub fn renderer() -> String {
    std::env::var(RENDERER_VAR)
        .ok()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| DEFAULT_RENDERER.to_owned())
}
