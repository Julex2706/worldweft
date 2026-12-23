#![allow(clippy::too_many_arguments)]

use worldweft::prelude::*;

const WIDTH: usize = 12;
const HEIGHT: usize = 7;

// Components

struct Player;
struct Wall;
struct Coin;
struct Enemy;
struct ExitDoor;
struct Collected;
struct Chest;
struct OpenChest;

struct Position {
    x: usize,
    y: usize,
}

make_component!(
    Player, Wall, Coin, Enemy, ExitDoor, Collected, Chest, OpenChest, Position
);

// Resources

struct Score(usize);

struct GameState {
    won: bool,
    lost: bool,
}

make_resource!(Score, GameState);

// Events

struct PlayerMoved {
    entity: Entity,
    to: (usize, usize),
}

struct CoinCollected;
struct PlayerHit;
struct ExitReached;
struct FirstFrame;
struct Retry;
struct ChestOpened(Entity);
struct ChestChanged;

make_event!(
    PlayerMoved,
    CoinCollected,
    PlayerHit,
    ExitReached,
    FirstFrame,
    Retry,
    ChestOpened,
    ChestChanged
);

// Plugins

struct GameSetupPlugin;

impl GameSetupPlugin {
    fn spawn_wall(world: &mut World, x: usize, y: usize) {
        world.spawn().insert(Wall).insert(Position { x, y });
    }

    fn spawn_coin(world: &mut World, x: usize, y: usize) {
        world.spawn().insert(Coin).insert(Position { x, y });
    }

    fn spawn_enemy(world: &mut World, x: usize, y: usize) {
        world.spawn().insert(Enemy).insert(Position { x, y });
    }

    fn spawn_chest(world: &mut World, x: usize, y: usize, coins: usize) {
        world
            .spawn()
            .insert(Chest)
            .insert(Position { x, y })
            .with_children(|children| {
                for _ in 0..coins {
                    children.spawn().insert(Coin);
                }
            });
    }

    fn startup(world: &mut World) {
        // Boundary walls
        for x in 0..WIDTH {
            Self::spawn_wall(world, x, 0);
            Self::spawn_wall(world, x, HEIGHT - 1);
        }

        for y in 1..HEIGHT - 1 {
            Self::spawn_wall(world, 0, y);
            Self::spawn_wall(world, WIDTH - 1, y);
        }

        // Interior walls
        for (x, y) in [
            (3, 2),
            (3, 3),
            (3, 4),
            (4, 2),
            (5, 2),
            (7, 2),
            (8, 2),
            (4, 4),
            (5, 4),
        ] {
            Self::spawn_wall(world, x, y);
        }

        // Coins
        Self::spawn_coin(world, 4, 1);
        Self::spawn_coin(world, 8, 3);
        Self::spawn_coin(world, 2, 5);

        // Chest
        Self::spawn_chest(world, 6, 1, 3);
        Self::spawn_chest(world, 9, 1, 5);

        // Enemies
        Self::spawn_enemy(world, 4, 3);
        Self::spawn_enemy(world, 8, 5);

        // Exit door
        world
            .spawn()
            .insert(ExitDoor)
            .insert(Position { x: 10, y: 5 });

        // Player
        world.spawn().insert(Player).insert(Position { x: 1, y: 1 });

        // FirstFrame
        world.get_resource_mut::<Events>().unwrap().send(FirstFrame);
    }
}

impl Plugin for GameSetupPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Score(0))
            .insert_resource(GameState {
                won: false,
                lost: false,
            })
            .add_startup(Self::startup);
    }
}

// Movement

struct MovementPlugin;

impl MovementPlugin {
    fn movement(
        player: Single<(Entity, &mut Position), With<Player>>,
        walls: Query<&Position, With<Wall>>,
        input: Res<Input>,
        state: Res<GameState>,
        mut events: ResMut<Events>,
    ) {
        if state.won || state.lost {
            return;
        }

        let (entity, mut position) = player.into_inner();

        let to = if input.pressed(Key::Up) {
            position.y.checked_sub(1).map(|y| (position.x, y))
        } else if input.pressed(Key::Down) {
            Some((position.x, position.y + 1))
        } else if input.pressed(Key::Left) {
            position.x.checked_sub(1).map(|x| (x, position.y))
        } else if input.pressed(Key::Right) {
            Some((position.x + 1, position.y))
        } else {
            None
        };

        let Some((x, y)) = to else {
            return;
        };

        if x >= WIDTH || y >= HEIGHT {
            return;
        }

        if walls.iter().any(|wall| wall.x == x && wall.y == y) {
            return;
        }

        position.x = x;
        position.y = y;

        events.send(PlayerMoved { entity, to: (x, y) });
    }
}

impl Plugin for MovementPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(Self::movement);
    }
}

// Collection

struct CollectionPlugin;

impl CollectionPlugin {
    fn collect_coins(
        mut commands: Commands,
        mut events: ResMut<Events>,
        coins: Query<(Entity, &Position), With<Coin>>,
    ) {
        let collected: Vec<_> = events
            .read()
            .flat_map(|PlayerMoved { to, .. }| {
                coins
                    .iter()
                    .filter(|(_, position)| position.x == to.0 && position.y == to.1)
                    .map(|(coin, position)| (coin, position.x, position.y))
            })
            .collect();

        for (coin, x, y) in collected {
            commands.entity(coin).despawn();

            // Spawn a temporary visual marker.
            commands.spawn().insert(Collected).insert(Position { x, y });

            events.send(CoinCollected);
        }
    }

    fn chest_detection(
        mut events: ResMut<Events>,
        chests: Query<(Entity, &Position), With<Chest>>,
    ) {
        let opened: Vec<_> = events
            .read()
            .filter_map(|PlayerMoved { to, .. }| {
                chests
                    .iter()
                    .find(|(_, position)| position.x == to.0 && position.y == to.1)
                    .map(|(entity, _)| entity)
            })
            .collect();

        for chest in opened {
            events.send(ChestOpened(chest));
        }
    }

    fn open_chests(
        mut commands: Commands,
        mut events: ResMut<Events>,
        chests: Query<(Entity, &Children), With<Chest>>,
    ) {
        let opened: Vec<_> = events.read().map(|ChestOpened(entity)| *entity).collect();

        for chest in opened {
            let Some((_, children)) = chests.iter().find(|(entity, _)| *entity == chest) else {
                continue;
            };

            let children = children.children.clone();

            // Collect the chest's contents.
            for child in children {
                commands.entity(child).despawn();
                events.send(CoinCollected);
            }

            // Keep the chest, but change its component.
            commands.entity(chest).remove::<Chest>().insert(OpenChest);

            events.send(ChestChanged);
        }
    }

    fn update_score(mut score: ResMut<Score>, events: Res<Events>) {
        for _ in events.read::<CoinCollected>() {
            score.0 += 1;
        }
    }
}

impl Plugin for CollectionPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(Self::collect_coins)
            .add_system(Self::chest_detection)
            .add_system(Self::open_chests)
            .add_system(Self::update_score);
    }
}

// Game rules

struct GameRulesPlugin;

impl GameRulesPlugin {
    fn enemy_collision(mut events: ResMut<Events>, enemies: Query<&Position, With<Enemy>>) {
        let hits: Vec<_> = events
            .read()
            .filter_map(|PlayerMoved { entity, to }| {
                enemies
                    .iter()
                    .any(|enemy| enemy.x == to.0 && enemy.y == to.1)
                    .then_some(*entity)
            })
            .collect();

        for _ in hits {
            events.send(PlayerHit);
        }
    }

    fn exit_detection(mut events: ResMut<Events>, exit: Single<&Position, With<ExitDoor>>) {

        let reached = events.read().find(|PlayerMoved { to, .. }| {
            exit.x == to.0 && exit.y == to.1
        }).is_some();

        if reached {
            events.send(ExitReached);
        }
    }

    fn update_game_state(mut state: ResMut<GameState>, mut events: ResMut<Events>) {
        let won = events.has::<ExitReached>();
        let lost = events.has::<PlayerHit>();

        if !state.won && !state.lost && (won || lost) {
            state.won = won;
            state.lost = lost;

            events.send(Retry);
        }
    }
}

impl Plugin for GameRulesPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(Self::enemy_collision)
            .add_system(Self::exit_detection)
            .add_system(Self::update_game_state);
    }
}

struct GamePresentationPlugin;

impl GamePresentationPlugin {
    fn spawn_wall_commands(commands: &mut Commands, x: usize, y: usize) {
        commands.spawn().insert(Wall).insert(Position { x, y });
    }

    fn spawn_chest_commands(commands: &mut Commands, x: usize, y: usize, coins: usize) {
        commands
            .spawn()
            .insert(Chest)
            .insert(Position { x, y })
            .with_children(|children| {
                for _ in 0..coins {
                    children.spawn().insert(Coin);
                }
            });
    }

    fn spawn_board(commands: &mut Commands) {
        // Boundary walls
        for x in 0..WIDTH {
            Self::spawn_wall_commands(commands, x, 0);
            Self::spawn_wall_commands(commands, x, HEIGHT - 1);
        }

        for y in 1..HEIGHT - 1 {
            Self::spawn_wall_commands(commands, 0, y);
            Self::spawn_wall_commands(commands, WIDTH - 1, y);
        }

        // Interior walls
        for (x, y) in [
            (3, 2),
            (3, 3),
            (3, 4),
            (4, 2),
            (5, 2),
            (7, 2),
            (8, 2),
            (4, 4),
            (5, 4),
        ] {
            Self::spawn_wall_commands(commands, x, y);
        }

        // Coins
        for (x, y) in [(4, 1), (8, 3), (2, 5)] {
            commands.spawn().insert(Coin).insert(Position { x, y });
        }

        // Chest
        Self::spawn_chest_commands(commands, 6, 1, 3);
        Self::spawn_chest_commands(commands, 9, 1, 5);

        // Enemies
        for (x, y) in [(4, 3), (8, 5)] {
            commands.spawn().insert(Enemy).insert(Position { x, y });
        }

        // Exit door
        commands
            .spawn()
            .insert(ExitDoor)
            .insert(Position { x: 10, y: 5 });

        // Player
        commands
            .spawn()
            .insert(Player)
            .insert(Position { x: 1, y: 1 });
    }

    fn retry(
        input: Res<Input>,
        mut state: ResMut<GameState>,
        entities: Query<Entity>,
        mut commands: Commands,
        mut score: ResMut<Score>,
        mut events: ResMut<Events>,
    ) {
        if !state.won && !state.lost {
            return;
        }

        if !input.pressed(Key::Char('r')) {
            return;
        }

        // Despawn everything from the previous game.
        for entity in entities.iter() {
            commands.entity(entity).despawn();
        }

        // Reset game state.
        state.won = false;
        state.lost = false;
        score.0 = 0;

        // Create a fresh board.
        Self::spawn_board(&mut commands);

        // Trigger the initial game render.
        events.send(FirstFrame);
    }

    fn quit(input: Res<Input>, mut exit: ResMut<Exit>) {
        if input.pressed(Key::Char('q')) {
            exit.request();
        }
    }

    fn render_game(
        player: Single<&Position, With<Player>>,
        walls: Query<&Position, With<Wall>>,
        coins: Query<&Position, With<Coin>>,
        enemies: Query<&Position, With<Enemy>>,
        exit: Single<&Position, With<ExitDoor>>,
        chests: Query<(&Position, &Children), With<Chest>>,
        open_chests: Query<&Position, With<OpenChest>>,
        collected: Query<&Position, With<Collected>>,
        score: Res<Score>,
        state: Res<GameState>,
        events: Res<Events>,
    ) {
        if state.won || state.lost {
            return;
        }

        if !events.has::<PlayerMoved>()
            && !events.has::<FirstFrame>()
            && !events.has::<CoinCollected>()
            && !events.has::<ChestChanged>()
        {
            return;
        }

        print!("\x1B[2J\x1B[H");


        let mut grid = vec![vec!['.'; WIDTH]; HEIGHT];

        for wall in walls.iter() {
            grid[wall.y][wall.x] = '#';
        }

        for coin in coins.iter() {
            grid[coin.y][coin.x] = '$';
        }

        for enemy in enemies.iter() {
            grid[enemy.y][enemy.x] = 'E';
        }

        grid[exit.y][exit.x] = 'X';

        for (position, children) in chests.iter() {
            grid[position.y][position.x] =
                char::from_digit(children.children.len() as u32, 10).unwrap()
        }

        for chest in open_chests.iter() {
            grid[chest.y][chest.x] = 'O';
        }

        for marker in collected.iter() {
            grid[marker.y][marker.x] = '+';
        }

        grid[player.y][player.x] = '@';

        println!("\n\n");

        for row in &grid {
            println!("{}", row.iter().collect::<String>());
        }

        println!("\nCoins: {}", score.0);
    }

    fn render_retry(state: Res<GameState>, events: Res<Events>) {
        if !state.won && !state.lost {
            return;
        }

        if !events.has::<Retry>() {
            return;
        }

        print!("\x1B[2J\x1B[H");

        println!("\n\n");

        if state.won {
            println!("You escaped! Congratulations!");
        } else {
            println!("An enemy caught you! Game over!");
        }

        println!("\nPress R to retry or Q to quit.");
    }
}

impl Plugin for GamePresentationPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(Self::retry)
            .add_system(Self::quit)
            .add_system(Self::render_game)
            .add_system(Self::render_retry);
    }
}

// Main

fn main() -> std::io::Result<()> {
    App::new()
        .add_plugin(GameSetupPlugin)
        .add_plugin(MovementPlugin)
        .add_plugin(CollectionPlugin)
        .add_plugin(GameRulesPlugin)
        .add_plugin(GameRulesPlugin)
        .add_plugin(GamePresentationPlugin)
        .run()
}