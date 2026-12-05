//! Проект из боковой панели перетаскивается в область и из одной области в другую.

mod common;
#[path = "common/projects.rs"]
mod projects;

use common::{Result, run};
use projects::{open_window, project};
use slint::{ComponentHandle, LogicalSize, Model};
use tally_app::{Command, NewArea, NewProject};
use tally_store::Store;
use tally_ui::ui::{DropSurface, SideKind, Theme};

#[test]
fn dragging_a_sidebar_project_puts_it_in_an_area_and_can_move_it_again() -> Result {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("tally.db");
    let mut store = Store::open(&path)?;
    run(
        &mut store,
        Command::AddArea(NewArea {
            title: "Дом".into(),
        }),
    )?;
    run(
        &mut store,
        Command::AddArea(NewArea {
            title: "Работа".into(),
        }),
    )?;
    project(&mut store, "Сад")?;
    run(
        &mut store,
        Command::AddProject(NewProject {
            title: "Ремонт".into(),
            area: Some("Дом".into()),
        }),
    )?;
    let snapshot = store.read().snapshot()?;
    let home = snapshot
        .areas
        .iter()
        .find(|area| area.title == "Дом")
        .ok_or("нет области")?
        .id;
    let work = snapshot
        .areas
        .iter()
        .find(|area| area.title == "Работа")
        .ok_or("нет области")?
        .id;

    let (window, _bound) = open_window(&path, std::convert::identity)?;
    window.window().set_size(LogicalSize::new(1000.0, 800.0));
    let theme = window.global::<Theme<'_>>();
    let side = |title: &str| -> Result<(i32, f32, bool)> {
        let mut top = 0.0;
        for (index, item) in window.get_sidebar().iter().enumerate() {
            let height = if item.kind == SideKind::Gap {
                theme.get_side_gap_height()
            } else {
                theme.get_side_row_height()
            };
            if item.title == title {
                return Ok((i32::try_from(index)?, top, item.draggable));
            }
            top += height;
        }
        Err(format!("нет «{title}» в панели").into())
    };
    let drop_on = |from: &str, onto: &str| -> Result {
        let (source, _, draggable) = side(from)?;
        let (_, top, _) = side(onto)?;
        assert!(draggable, "«{from}» нельзя перетащить");
        assert!(window.invoke_drag_begin_side(source));
        let y = top + theme.get_side_row_height() * 0.5;
        window.invoke_drag_hover(DropSurface::Sidebar, y);
        assert!(
            window.get_drag_highlight().starts_with("area:")
                || window.get_drag_highlight().starts_with("project:"),
            "нет подсветки области, «{}»",
            window.get_drag_highlight()
        );
        window.invoke_drag_end(DropSurface::Sidebar, y);
        Ok(())
    };

    let garden = || -> Result<_> {
        Ok(store
            .read()
            .snapshot()?
            .projects
            .into_iter()
            .find(|project| project.title == "Сад")
            .ok_or("нет проекта")?)
    };
    drop_on("Сад", "Дом")?;
    assert_eq!(garden()?.area, Some(home));

    let history = store.read().history()?.len();
    let (source, _, _) = side("Сад")?;
    let (_, top, _) = side("Дом")?;
    assert!(window.invoke_drag_begin_side(source));
    let y = top + theme.get_side_row_height() * 0.5;
    window.invoke_drag_hover(DropSurface::Sidebar, y);
    assert!(window.get_drag_highlight().is_empty(), "своя область");
    window.invoke_drag_end(DropSurface::Sidebar, y);
    assert_eq!(store.read().history()?.len(), history);
    assert!(!window.get_drag_active());

    drop_on("Ремонт", "Работа")?;
    let repair = store
        .read()
        .snapshot()?
        .projects
        .into_iter()
        .find(|project| project.title == "Ремонт")
        .ok_or("нет ремонта")?;
    assert_eq!(repair.area, Some(work));

    // Отпускание на проекте внутри области кладёт перетаскиваемый проект в неё же.
    drop_on("Сад", "Ремонт")?;
    assert_eq!(garden()?.area, Some(work));

    assert!(window.invoke_key("z".into(), true, false, false, false));
    assert_eq!(garden()?.area, Some(home));
    assert!(window.invoke_key("z".into(), true, false, false, false));
    let repair = store
        .read()
        .snapshot()?
        .projects
        .into_iter()
        .find(|project| project.title == "Ремонт")
        .ok_or("нет ремонта")?;
    assert_eq!(repair.area, Some(home));
    Ok(())
}
