//! The title's career page: one screen with a captain and a hull, each picked and
//! previewed independently and in any order, the captain in command's skills raised in
//! place with career points, and a button that locks the pair in and launches the run.
//! Nothing is locked until that button. Every captain keeps a career of their own, so
//! taking another to sea loses nothing.
use super::*;
use crate::career::{CareerBook, Launch};
use crate::crew_book::CrewBook;
use crate::state::PlayerHelm;
use shipvivor_campaign::crew::{Skill, Wardroom};
use shipvivor_campaign::{CareerStart, StartingHull};
use shipvivor_encounter::MainShell;
use shipvivor_shipyard::TubeAim;

/// The career page's own root, drawn over the screen root as the career changes.
#[derive(Component)]
pub(crate) struct CareerPage;

/// Choices on the career page, opening it, and the launch's hand-over to the chart.
/// Anything else goes on to the run.
pub fn choose(
    In(action): In<Option<Action>>,
    mut run: ResMut<Campaign>,
    mut book: ResMut<CareerBook>,
    crew: Res<CrewBook>,
    helm: Res<PlayerHelm>,
) -> Option<Action> {
    // The ship has sailed off: the chart of anchorages takes the screen, as for any run.
    if let Some(launch) = book.launch.as_mut()
        && launch.sailed()
        && !launch.arrived
    {
        launch.arrived = true;
        run.title_page = crate::state::TitlePage::Menu;
        return Some(Action::Start);
    }
    let action = action?;
    if book.launch.is_some() && run.screen() == Screen::Career {
        // The sail is skipped by its own click or ESC; nothing else is taken meanwhile.
        return None;
    }
    let wardroom = &crew.wardroom;
    match (run.screen(), action) {
        // A plain new run is no career's.
        (Screen::Title, Action::Start) => {
            run.career = None;
            return Some(action);
        }
        (Screen::Title, Action::Career) => {
            run.title_page = crate::state::TitlePage::Career;
            book.open_page(&crew);
        }
        (Screen::Career, Action::Title) => run.title_page = crate::state::TitlePage::Menu,
        (Screen::Career, Action::PickCaptain(at)) => {
            if at < wardroom.captains.len() && book.captain != at {
                book.captain = at;
                book.choosing_recruit = false;
                book.crew_page = 0;
                book.revision = book.revision.wrapping_add(1);
            }
        }
        (Screen::Career, Action::CareerRecruits(show)) => {
            book.choosing_recruit = show;
            book.crew_page = 0;
            book.revision = book.revision.wrapping_add(1);
        }
        (Screen::Career, Action::CrewPage(page)) => {
            book.crew_page = page;
            book.revision = book.revision.wrapping_add(1);
        }
        (Screen::Career, Action::Vessel(hull)) => {
            if book.hull != hull {
                book.hull = hull;
                book.revision = book.revision.wrapping_add(1);
            }
        }
        (Screen::Career, Action::Raise(at)) => {
            // The previewed captain spends their own career's points.
            let Some(picked) = wardroom.captains.get(book.captain).map(|c| c.id.clone()) else {
                return None;
            };
            let Some(career) = book.roster.get_mut(&picked) else {
                return None;
            };
            let Some(&(skill, _)) = career.skills.get(at) else {
                return None;
            };
            if career.raise(skill, wardroom) {
                book.changed();
            }
        }
        // The career captain of the run just ended takes a card from its hand.
        (Screen::Won(_) | Screen::Lost, Action::Recruit(at)) => {
            let Some(id) = run.captain.as_ref().map(|c| c.id.clone()) else {
                return None;
            };
            if let Some(career) = book.roster.get_mut(&id)
                && career.take(at, wardroom)
            {
                book.changed();
            }
        }
        (Screen::Career, Action::Recruit(at) | Action::Appoint(at)) => {
            let Some(picked) = wardroom.captains.get(book.captain).map(|c| c.id.clone()) else {
                return None;
            };
            let Some(career) = book.roster.get_mut(&picked) else {
                return None;
            };
            let done = match action {
                Action::Recruit(_) => career.take(at, wardroom),
                _ => match career.officers.get(at).map(|r| r.officer.clone()) {
                    // Seat them to sail, or stand them down if they're seated.
                    Some(officer) => career.toggle_seat(&officer, wardroom),
                    None => false,
                },
            };
            if done {
                book.choosing_recruit = false;
                book.crew_page = 0;
                book.changed();
            }
        }
        (Screen::Career, Action::Launch) => {
            let Some(captain) = wardroom.captains.get(book.captain) else {
                return None;
            };
            // A captain who has not sailed yet begins their career; one who has takes up
            // their own where they left it.
            let aboard = book.roster.enlist(captain).aboard(wardroom);
            book.roster.last = Some(captain.id.clone());
            book.changed();
            run.career = Some(CareerStart {
                hull: book.hull,
                captain: aboard,
            });
            // The game opens on this ship next time, under this captain.
            crate::career::keep_ship(book.hull);
            book.launch = Some(Launch {
                elapsed: 0.,
                anchor: PlayerHelm(helm.0.clone()),
                arrived: false,
            });
            book.revision = book.revision.wrapping_add(1);
        }
        (Screen::Career, _) => {}
        _ => return Some(action),
    }
    None
}

/// Draw the career page on show, again whenever the career or a pick changes, and take
/// it down on leaving or while the ship sails off.
pub fn draw(
    mut cmd: Commands,
    run: Res<Campaign>,
    book: Res<CareerBook>,
    crew: Res<CrewBook>,
    art: Option<Res<crate::insignia::Insignia>>,
    captain_art: Option<Res<crate::captain::CaptainArt>>,
    pages: Query<Entity, With<CareerPage>>,
    mut last: Local<Option<u32>>,
) {
    let showing = run.screen() == Screen::Career && book.launch.is_none();
    let key = showing.then_some(book.revision);
    if *last == key && !crew.is_changed() {
        return;
    }
    *last = key;
    for page in &pages {
        cmd.entity(page).despawn();
    }
    let Some(art) = art.filter(|_| showing) else {
        return;
    };
    let root = cmd
        .spawn((
            CareerPage,
            GlobalZIndex(1),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .id();
    let face = &art.display_face;
    let wardroom = &crew.wardroom;
    let career = wardroom
        .captains
        .get(book.captain)
        .and_then(|c| book.roster.get(&c.id));
    deck::backdrop(&mut cmd, root);
    deck::hull(&mut cmd, root, &art, book.hull);
    deck::captain(
        &mut cmd,
        root,
        &art,
        &book,
        wardroom,
        captain_art.as_deref(),
    );
    manifest::draw(&mut cmd, root, &art, wardroom, career, &book);
    deck::sail(&mut cmd, root, face, &art);
    deck::tooltip(&mut cmd, root);
}

mod deck;
mod manifest;
pub(crate) use deck::{CareerHint, hover};

pub(super) fn card_fill() -> Color {
    Color::srgb_u8(14, 34, 44)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Mode;

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(Campaign::new(Mode::Title))
            .insert_resource(PlayerHelm::cruising())
            .add_plugins(crate::crew_book::CrewBookPlugin)
            .init_resource::<CareerBook>()
            .init_resource::<Events>()
            .add_systems(
                Update,
                (|mut events: ResMut<Events>| events.0.pop())
                    .pipe(choose)
                    .pipe(|In(rest): In<Option<Action>>, mut events: ResMut<Events>| {
                        events.1 = rest;
                    }),
            );
        app
    }

    #[derive(Resource, Default)]
    struct Events(Vec<Action>, Option<Action>);

    fn press(app: &mut App, action: Action) -> Option<Action> {
        app.world_mut().resource_mut::<Events>().0.push(action);
        app.update();
        app.world_mut().resource_mut::<Events>().1.take()
    }

    fn screen(app: &App) -> Screen {
        app.world().resource::<Campaign>().screen()
    }

    fn book(app: &mut App) -> Mut<'_, CareerBook> {
        app.world_mut().resource_mut::<CareerBook>()
    }

    #[test]
    fn captain_and_hull_are_picked_in_any_order_and_locked_in_only_at_the_launch() {
        let wardroom = Wardroom::stock();
        let mut app = app();
        assert_eq!(press(&mut app, Action::Career), None);
        assert_eq!(screen(&app), Screen::Career);
        // The first captain and the light cruiser are picked, so the launch works at once.
        assert_eq!(book(&mut app).captain, 0);
        assert_eq!(book(&mut app).hull, StartingHull::LightCruiser);
        // Picks preview, in any order, and lock nothing in.
        press(&mut app, Action::Vessel(StartingHull::HeavyDestroyer));
        press(&mut app, Action::PickCaptain(2));
        press(&mut app, Action::PickCaptain(1));
        assert!(book(&mut app).roster.careers().is_empty());
        assert!(app.world().resource::<Campaign>().career.is_none());

        // The launch locks both in, sails, and hands over to the chart of anchorages.
        assert_eq!(press(&mut app, Action::Launch), None);
        let roster = book(&mut app).roster.clone();
        assert!(roster.get(&wardroom.captains[1].id).is_some());
        assert_eq!(
            roster.last.as_deref(),
            Some(wardroom.captains[1].id.as_str())
        );
        let start = app.world().resource::<Campaign>().career.clone().unwrap();
        assert_eq!(start.hull, StartingHull::HeavyDestroyer);
        assert_eq!(start.captain.id, wardroom.captains[1].id);
        // Nothing else is taken while she sails.
        assert_eq!(press(&mut app, Action::Title), None);
        assert_eq!(screen(&app), Screen::Career);
        book(&mut app).launch.as_mut().unwrap().skip();
        assert_eq!(press(&mut app, Action::Title), Some(Action::Start));
        assert!(book(&mut app).launch.as_ref().unwrap().arrived);
        // A plain new run from the title is no career's.
        assert_eq!(press(&mut app, Action::Start), Some(Action::Start));
        assert!(app.world().resource::<Campaign>().career.is_none());
    }

    #[test]
    fn each_captain_raises_their_own_skills_and_keeps_their_career_when_another_sails() {
        let wardroom = Wardroom::stock();
        let mut app = app();
        let (thorne, marrack) = (&wardroom.captains[2], &wardroom.captains[0]);
        book(&mut app).roster.enlist(thorne).points = 6;
        book(&mut app).roster.enlist(marrack).points = 6;
        book(&mut app).roster.last = Some(thorne.id.clone());
        press(&mut app, Action::Career);
        // The page opens on the captain who sailed last.
        assert_eq!(book(&mut app).captain, 2);
        press(&mut app, Action::Raise(0));
        let raised = book(&mut app).roster.get(&thorne.id).cloned().unwrap();
        assert_eq!((raised.skills[0].1, raised.points), (2, 0));
        // Another captain spends their own points, and launching with them takes
        // nothing from the first.
        press(&mut app, Action::PickCaptain(0));
        press(&mut app, Action::Raise(0));
        assert_eq!(book(&mut app).roster.get(&marrack.id).unwrap().points, 0);
        press(&mut app, Action::Launch);
        let roster = book(&mut app).roster.clone();
        assert_eq!(roster.get(&thorne.id), Some(&raised));
        assert_eq!(roster.last.as_deref(), Some(marrack.id.as_str()));
        let start = app.world().resource::<Campaign>().career.clone().unwrap();
        assert_eq!(
            start.captain.skills,
            roster.get(&marrack.id).unwrap().skills
        );
    }

    #[test]
    fn a_waiting_hand_is_taken_on_the_career_page_and_officers_change_places() {
        use shipvivor_campaign::career::Dealt;
        let wardroom = Wardroom::stock();
        let mut app = app();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Font>>()
            .add_systems(Startup, crate::insignia::setup)
            .add_systems(PostUpdate, draw);
        let shows = |app: &mut App, action: Action| {
            let world = app.world_mut();
            world.query::<&Action>().iter(world).any(|a| *a == action)
        };
        let thorne = &wardroom.captains[2];
        {
            let mut book = book(&mut app);
            let career = book.roster.enlist(thorne);
            career.hand = Some(Dealt {
                seed: 9,
                stars: 4,
                cards: vec!["rao".into(), "marsk".into()],
                taken: None,
            });
            book.roster.last = Some(thorne.id.clone());
        }
        press(&mut app, Action::Career);
        assert!(shows(&mut app, Action::Launch));
        assert!(shows(
            &mut app,
            Action::Vessel(StartingHull::HeavyDestroyer)
        ));
        assert!(shows(&mut app, Action::PickCaptain(1)));
        assert!(shows(&mut app, Action::CareerRecruits(true)));
        assert!(!shows(&mut app, Action::Recruit(1)));
        press(&mut app, Action::CareerRecruits(true));
        assert!(shows(&mut app, Action::CareerRecruits(false)));
        assert!(shows(&mut app, Action::Recruit(1)));
        press(&mut app, Action::Recruit(1));
        assert!(shows(&mut app, Action::Appoint(0)));
        assert!(!shows(&mut app, Action::Recruit(0)));
        let career = book(&mut app).roster.get(&thorne.id).cloned().unwrap();
        assert!(!career.hand.as_ref().unwrap().waiting());
        assert_eq!(career.officers.len(), 1);
        assert!(career.recruit("marsk").unwrap().appointed);
        // A second card can't be taken from the same hand.
        press(&mut app, Action::Recruit(0));
        assert_eq!(
            book(&mut app)
                .roster
                .get(&thorne.id)
                .unwrap()
                .officers
                .len(),
            1
        );

        // Rao joins from a later hand in reserve, replacing no one; appointed, Rao takes
        // engineering, and Marsk can be put back.
        book(&mut app).roster.get_mut(&thorne.id).unwrap().hand = Some(Dealt {
            seed: 10,
            stars: 4,
            cards: vec!["rao".into()],
            taken: None,
        });
        press(&mut app, Action::Recruit(0));
        let career = book(&mut app).roster.get(&thorne.id).cloned().unwrap();
        assert!(!career.recruit("rao").unwrap().appointed);
        assert!(career.recruit("marsk").unwrap().appointed);
        press(&mut app, Action::Appoint(1));
        let career = book(&mut app).roster.get(&thorne.id).cloned().unwrap();
        assert!(career.recruit("rao").unwrap().appointed);
        assert!(!career.recruit("marsk").unwrap().appointed);
        press(&mut app, Action::Appoint(0));
        let career = book(&mut app).roster.get(&thorne.id).cloned().unwrap();
        assert!(career.recruit("marsk").unwrap().appointed);
        assert!(!career.recruit("rao").unwrap().appointed);
        // Clicked again, a seated officer stands down and the post sails empty.
        press(&mut app, Action::Appoint(0));
        let career = book(&mut app).roster.get(&thorne.id).cloned().unwrap();
        assert_eq!(career.seated(), 0);
    }
}
