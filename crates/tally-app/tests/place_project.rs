//! Проект можно положить в область после создания и перенести в другую.

use jiff::Timestamp;
use jiff::civil::date;
use tally_app::{Clock, Command, Error, NewArea, NewProject, execute};
use tally_core::AreaId;
use tally_store::Store;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const CLOCK: Clock = Clock {
    today: date(2026, 11, 20),
    now: Timestamp::UNIX_EPOCH,
};

fn area(store: &mut Store, title: &str) -> Result<AreaId> {
    let done = execute(
        store,
        &Command::AddArea(NewArea {
            title: title.into(),
        }),
        CLOCK,
    )?;
    Ok(done
        .snapshot
        .areas
        .iter()
        .find(|area| area.title == title)
        .ok_or("нет области")?
        .id)
}

fn project(store: &mut Store, title: &str) -> Result<tally_core::Project> {
    let done = execute(
        store,
        &Command::AddProject(NewProject {
            title: title.into(),
            area: None,
        }),
        CLOCK,
    )?;
    Ok(done
        .snapshot
        .projects
        .iter()
        .find(|project| project.title == title)
        .ok_or("нет проекта")?
        .clone())
}

#[test]
fn a_project_moves_into_an_area_and_between_areas() -> Result {
    let mut store = Store::open_in_memory()?;
    let home = area(&mut store, "Дом")?;
    let work = area(&mut store, "Работа")?;
    let garden = project(&mut store, "Сад")?;
    assert_eq!(garden.area, None);

    let moved = execute(
        &mut store,
        &Command::PlaceProject {
            project: garden.id,
            expected_updated_at: garden.sync.updated_at,
            area: home,
        },
        CLOCK,
    )?;
    assert!(moved.seq.is_some());
    assert_eq!(
        store.read().project(garden.id)?.ok_or("нет проекта")?.area,
        Some(home)
    );

    let updated_at = store
        .read()
        .project(garden.id)?
        .ok_or("нет проекта")?
        .sync
        .updated_at;
    let same = execute(
        &mut store,
        &Command::PlaceProject {
            project: garden.id,
            expected_updated_at: updated_at,
            area: home,
        },
        CLOCK,
    )?;
    assert_eq!(same.seq, None);

    let current = store.read().project(garden.id)?.ok_or("нет проекта")?;
    let again = execute(
        &mut store,
        &Command::PlaceProject {
            project: garden.id,
            expected_updated_at: current.sync.updated_at,
            area: work,
        },
        CLOCK,
    )?;
    assert!(again.seq.is_some());
    assert_eq!(
        store.read().project(garden.id)?.ok_or("нет проекта")?.area,
        Some(work)
    );

    execute(&mut store, &Command::Undo, CLOCK)?;
    assert_eq!(
        store.read().project(garden.id)?.ok_or("нет проекта")?.area,
        Some(home)
    );
    execute(&mut store, &Command::Undo, CLOCK)?;
    assert_eq!(
        store.read().project(garden.id)?.ok_or("нет проекта")?.area,
        None
    );

    let stale = execute(
        &mut store,
        &Command::PlaceProject {
            project: garden.id,
            expected_updated_at: garden.sync.updated_at,
            area: home,
        },
        CLOCK,
    );
    assert!(matches!(stale, Err(Error::Conflict(_))));
    Ok(())
}
