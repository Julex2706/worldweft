use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::io::{self, Write};
use std::iter::Iterator;
use std::time::Duration;
use worldweft::prelude::*;

// --- RoomNumber ---

#[derive(Copy, Clone, Eq, PartialEq)]
struct Room(usize);
make_component!(Room);

// --- Position ---

#[derive(Copy, Clone)]
struct Position {
    x: usize,
    y: usize,
}
make_component!(Position);
impl Position {
    fn new(x: usize, y: usize) -> Self {
        Self { x, y }
    }
}

// --- Directions ---

#[derive(Copy, Clone, Eq, PartialEq)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}
use Direction::*;
impl Direction {
    fn to_vec(self) -> (isize, isize) {
        match self {
            Up => (0, -1),
            Down => (0, 1),
            Left => (-1, 0),
            Right => (1, 0),
        }
    }

    fn turn_clockwise(self) -> Self {
        match self {
            Up => Right,
            Down => Left,
            Left => Up,
            Right => Down,
        }
    }

    fn turn_clockwise_times(mut self, amount: usize) -> Self {
        for _ in 0..amount % 4 {
            self = self.turn_clockwise();
        }
        self
    }

    fn turn(self, direction: Direction) -> Self {
        self.turn_clockwise_times(match direction {
            Up => 0,
            Down => 2,
            Left => 3,
            Right => 1,
        })
    }
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Up => "^",
            Down => "v",
            Left => "<",
            Right => ">",
        };

        write!(f, "{text}")
    }
}

// --- Objects ---

struct Player {
    direction: Direction,
}
impl Player {
    fn new(direction: Direction) -> Self {
        Self { direction }
    }
}

struct Wall;

struct Goal;

make_component!(Player, Wall, Goal);

// --- Buttons ---

#[derive(Copy, Clone)]
struct Button {
    direction: Direction,
    next_room: Room,
}
make_component!(Button);
impl Button {
    fn new(direction: Direction, next: usize) -> Self {
        Self {
            direction,
            next_room: Room(next),
        }
    }
}

// --- Resources ---

#[derive(Copy, Clone, Eq, PartialEq)]
enum GameState {
    Playing,
    Won,
    Waiting,
}

struct NumberOfRooms(usize);

#[derive(Default)]
struct Konami {
    enabled: bool,
    wanted: Vec<Key>,
    current: Vec<Key>,

    nest_index: usize,
    nest_path: Vec<Direction>,
    nest_path_index: usize,

    timer: Duration,

    last_pressed: VecDeque<Direction>,
}
impl Konami {
    fn new(wanted: Vec<Key>) -> Konami {
        Self {
            wanted,
            ..Default::default()
        }
    }

    /// # Panics
    ///
    /// Panics if already full.
    fn get_next(&self) -> Key {
        self.wanted[self.current.len()]
    }

    fn reset(&mut self) {
        *self = Self {
            wanted: std::mem::take(&mut self.wanted),
            ..Default::default()
        };
    }
}

make_resource!(GameState, NumberOfRooms, Konami);

// --- Events ---

#[derive(Copy, Clone)]
struct ButtonPressed {
    direction: Direction,
    next_room: Room,
}
make_event!(ButtonPressed);
impl ButtonPressed {
    fn new(direction: Direction, next: usize) -> Self {
        Self {
            direction,
            next_room: Room(next),
        }
    }
}

struct GoalReached;
struct PlayerMoved;
struct QueueRedraw;

struct QueueRestart;
make_event!(GoalReached, PlayerMoved, QueueRedraw, QueueRestart);

// --- Stdout Helpers ---

fn clear_screen() -> io::Result<()> {
    print!("\x1B[3J\x1B[2J\x1B[H");
    io::stdout().flush()
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct Color(u8, u8, u8);

impl Color {
    const PALETTE: [Self; 16] = [
        Self(255, 0, 77),    // Red
        Self(255, 119, 168), // Pink
        Self(255, 163, 0),   // Orange
        Self(255, 236, 39),  // Yellow
        Self(0, 228, 54),    // Green
        Self(0, 135, 81),    // Dark green
        Self(41, 173, 255),  // Blue
        Self(126, 37, 83),   // Purple
        Self(194, 195, 199), // Light gray
        Self(0, 135, 135),   // Teal
        Self(131, 118, 156), // Lavender
        Self(171, 82, 54),   // Brown
        Self(255, 204, 170), // Peach
        Self(29, 43, 83),    // Dark blue
        Self(95, 87, 79),    // Dark gray
        Self(255, 241, 232), // White
    ];

    fn of(num: usize) -> Self {
        Self::PALETTE[num % 16]
    }

    fn player_of(num: usize) -> Self {
        Self::PALETTE[(num + 8) % 16]
    }

    fn draw_str(self, text: &str) {
        print!("\x1B[38;2;{};{};{}m", self.0, self.1, self.2);
        print!("{text}");
        print!("\x1B[0m");
    }
}

// --- Get colors ---

impl Room {
    fn get_color(self) -> Color {
        Color::of(self.0)
    }

    fn get_player_color(self) -> Color {
        Color::player_of(self.0)
    }
}
impl Button {
    fn get_to_room_color(self) -> Color {
        self.next_room.get_color()
    }
}

// --- Characters ---

struct Characters;
impl Characters {
    fn get_floor() -> char {
        CHARACTERS.0
    }
    fn get_wall() -> char {
        CHARACTERS.1
    }
    fn get_player(direction: Direction) -> char {
        let player = CHARACTERS.2;
        player[direction as usize]
    }
    fn get_button(direction: Direction) -> char {
        let button = CHARACTERS.3;
        button[direction as usize]
    }
    fn get_goal() -> char {
        CHARACTERS.4
    }
}

impl Wall {
    fn get_char() -> char {
        Characters::get_wall()
    }
}
impl Player {
    fn get_char(&self) -> char {
        Characters::get_player(self.direction)
    }
}
impl Button {
    fn get_char(&self) -> char {
        Characters::get_button(self.direction)
    }
}
impl Goal {
    fn get_char() -> char {
        Characters::get_goal()
    }
}

// --- Startup ---

struct StartupPlugin<const NUMBER_OF_ROOMS: usize>;

impl<const N: usize> StartupPlugin<N> {
    fn spawn_in_room<C: Component>(
        number: usize,
        world: &mut World,
        x: usize,
        y: usize,
        component: C,
    ) {
        world
            .spawn()
            .insert(Position::new(x, y))
            .insert(component)
            .insert(Room(number));
    }

    fn make_room(number: usize, world: &mut World, has_buttons: bool, has_goal: bool) {
        for (y, line) in ROOM.lines().enumerate() {
            for (x, char) in line.chars().enumerate() {
                match char {
                    '.' => {}
                    '#' => Self::spawn_in_room(number, world, x, y, Wall),
                    '@' => Self::spawn_in_room(number, world, x, y, Player::new(Up)),
                    '^' => {
                        if has_buttons {
                            Self::spawn_in_room(number, world, x, y, Button::new(Up, number + 1));
                        }
                    }
                    'v' => {
                        if has_buttons {
                            Self::spawn_in_room(number, world, x, y, Button::new(Down, number + 1));
                        }
                    }
                    '<' => {
                        if has_buttons {
                            Self::spawn_in_room(number, world, x, y, Button::new(Left, number + 1));
                        }
                    }
                    '>' => {
                        if has_buttons {
                            Self::spawn_in_room(
                                number,
                                world,
                                x,
                                y,
                                Button::new(Right, number + 1),
                            );
                        }
                    }
                    '*' => {
                        if has_goal {
                            Self::spawn_in_room(number, world, x, y, Goal);
                        }
                    }
                    other => panic!("`{other}` is not a valid room character"),
                }
            }
        }
    }

    fn startup(world: &mut World) {
        assert!(N > 0, "The game must have at least one room.");

        world.insert_resource(NumberOfRooms(N));
        for i in 0..N - 1 {
            Self::make_room(i, world, true, false);
        }
        Self::make_room(N - 1, world, false, true);
    }

    fn restart(
        mut events: ResMut<Events>,
        mut players: Query<(&mut Player, &mut Position)>,
        mut state: ResMut<GameState>,
    ) {
        if !events.has::<QueueRestart>() {
            return;
        }

        let player_pos = ROOM
            .lines()
            .enumerate()
            .find_map(|(y, line)| {
                line.chars()
                    .enumerate()
                    .find(|(_, char)| *char == '@')
                    .map(|(x, _)| Position::new(x, y))
            })
            .expect("player is available");

        for (mut player, mut position) in players.iter_mut() {
            player.direction = Up;
            *position = player_pos;
        }

        *state = GameState::Playing;

        events.send(QueueRedraw);
    }
}

impl<const N: usize> Plugin for StartupPlugin<N> {
    fn build(&self, app: &mut App) {
        app.insert_resource(GameState::Playing)
            .add_startup(Self::startup)
            .add_system(Self::restart);
    }
}

// --- Rendering ---

struct RenderPlugin;

impl RenderPlugin {
    fn render(
        number_of_rooms: Res<NumberOfRooms>,
        walls: Query<(&Position, &Room), With<Wall>>,
        goals: Query<(&Position, &Room), With<Goal>>,
        players: Query<(&Position, &Room, &Player)>,
        buttons: Query<(&Position, &Room, &Button)>,
        events: Res<Events>,
        konami: Res<Konami>,
    ) {
        if !events.has::<QueueRedraw>() {
            return;
        }

        match clear_screen() {
            Ok(()) => {}
            Err(error) => eprintln!("Failed to clear screen: {error}"),
        }

        let room_height = ROOM.lines().count();
        let room_width = ROOM.lines().next().unwrap().chars().count();

        let mut rooms = (0..number_of_rooms.0)
            .map(|i| vec![vec![(Characters::get_floor(), Color::of(i)); room_width]; room_height])
            .collect::<Vec<_>>();
        for (position, room_number) in walls.iter() {
            rooms[room_number.0][position.y][position.x] =
                (Wall::get_char(), room_number.get_color());
        }
        for (position, room_number) in goals.iter() {
            rooms[room_number.0][position.y][position.x] =
                (Goal::get_char(), room_number.get_color());
        }
        for (position, room_number, button) in buttons.iter() {
            rooms[room_number.0][position.y][position.x] =
                (button.get_char(), button.get_to_room_color());
        }
        for (position, room_number, player) in players.iter() {
            rooms[room_number.0][position.y][position.x] =
                (player.get_char(), room_number.get_player_color());
        }

        for room_row in rooms.chunks(ROOM_ROW_LENGTH) {
            for y in 0..room_height {
                for room in room_row {
                    for x in 0..room_width {
                        let (character, color) = room[y][x];
                        color.draw_str(&character.to_string());
                    }
                    print!("  ");
                }
                println!();
            }
            println!();
        }

        if konami.enabled {
            for direction in &konami.last_pressed {
                Color::PALETTE[12].draw_str(&format!("{direction} "));
            }
            println!();
        }
    }

    fn print_win_message(konami: Res<Konami>, game_state: Res<GameState>, events: Res<Events>) {
        if *game_state != GameState::Won || !events.has::<GoalReached>() {
            return;
        }

        if konami.enabled {
            println!("This is how to beat it, good luck!");
        } else {
            println!("You WON!");
        }
        println!();
        println!("Press Q to exit or R to restart.");
    }
}

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(Self::render)
            .add_system(Self::print_win_message);
        app.world_mut()
            .get_resource_mut::<Events>()
            .unwrap()
            .send(QueueRedraw);
    }
}

// --- Input ---

struct InputPlugin;

impl InputPlugin {
    fn input(
        state: Res<GameState>,
        input: Res<Input>,
        mut events: ResMut<Events>,
        mut exit: ResMut<Exit>,
        mut konami: ResMut<Konami>,
    ) {
        if input.just_pressed(Key::Char('q')) {
            exit.request();
        }

        if input.just_pressed(Key::Char('r')) {
            konami.reset();
            events.send(QueueRestart);
        }

        if konami.enabled || *state != GameState::Playing || events.has::<PlayerMoved>() {
            return;
        }

        if input.just_pressed(Key::Up) || input.just_pressed(Key::Char('w')) {
            events.send(ButtonPressed::new(Up, 0));
        }
        if input.just_pressed(Key::Down) || input.just_pressed(Key::Char('s')) {
            events.send(ButtonPressed::new(Down, 0));
        }
        if input.just_pressed(Key::Left) || input.just_pressed(Key::Char('a')) {
            events.send(ButtonPressed::new(Left, 0));
        }
        if input.just_pressed(Key::Right) || input.just_pressed(Key::Char('d')) {
            events.send(ButtonPressed::new(Right, 0));
        }
    }
}

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(Self::input);
    }
}

// --- Logic ---

struct LogicPlugin;

impl LogicPlugin {
    fn move_player(
        mut state: ResMut<GameState>,
        mut players: Query<(&mut Player, &Room, &mut Position)>,
        walls: Query<(&Position, &Room), (With<Wall>, Without<Player>)>,
        buttons: Query<(&Position, &Room, &Button), Without<Player>>,
        goal: Single<(&Position, &Room), (With<Goal>, Without<Player>)>,
        mut events: ResMut<Events>,
    ) {
        if *state == GameState::Won {
            return;
        }

        let button_pressed: Vec<_> = events.read::<ButtonPressed>().copied().collect();

        let mut seen = HashSet::new();

        let (goal_position, goal_room) = goal.into_inner();

        for ButtonPressed {
            direction,
            next_room,
        } in button_pressed
        {
            if !seen.insert(next_room.0) {
                continue;
            }

            for (mut player, room, mut position) in players.iter_mut() {
                if next_room != *room {
                    continue;
                }

                match direction {
                    Up | Down => {
                        let (dx, dy) = player.direction.to_vec();
                        let sign = if direction == Up { 1 } else { -1 };

                        let x = position.x as isize + dx * sign;
                        let y = position.y as isize + dy * sign;

                        if x < 0 || y < 0 {
                            continue;
                        }

                        let x = x as usize;
                        let y = y as usize;

                        let blocked = walls.iter().any(|(wall_position, wall_room)| {
                            *wall_room == *room && wall_position.x == x && wall_position.y == y
                        });

                        if !blocked {
                            position.x = x;
                            position.y = y;

                            if let Some((_, _, button)) =
                                buttons.iter().find(|(button_position, button_room, _)| {
                                    **button_room == *room
                                        && button_position.x == x
                                        && button_position.y == y
                                })
                            {
                                events.send(ButtonPressed {
                                    direction: button.direction,
                                    next_room: button.next_room,
                                })
                            }

                            if *goal_room == *room && goal_position.x == x && goal_position.y == y {
                                events.send(GoalReached);
                                *state = GameState::Won;
                            }
                        }
                    }
                    turn => {
                        player.direction = player.direction.turn(turn);
                    }
                }
            }
        }

        if seen.len() > 0 {
            if *state != GameState::Won {
                *state = GameState::Waiting;
            }

            events.send(PlayerMoved);
            events.send(QueueRedraw);
        }
    }

    fn wait(mut state: ResMut<GameState>, events: Res<Events>) {
        if *state != GameState::Waiting || events.has::<PlayerMoved>() {
            return;
        }

        *state = GameState::Playing
    }
}

impl Plugin for LogicPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(Self::move_player).add_system(Self::wait);
    }
}

// --- Konami ---

struct KonamiPlugin;

impl KonamiPlugin {
    fn get_code(mut konami: ResMut<Konami>, input: Res<Input>, mut events: ResMut<Events>) {
        if konami.enabled
            || konami.current.len() == konami.wanted.len()
            || !input.any_just_pressed()
        {
            return;
        }

        let next = konami.get_next();

        if input.just_pressed(next) {
            konami.current.push(next);
        } else {
            konami.current.clear();
            return;
        }

        if konami.current.len() == konami.wanted.len() {
            konami.reset();
            konami.enabled = true;
            konami.nest_path = PATH_TO_BUTTONS.to_vec();
            events.send(QueueRestart);
        }
    }

    fn nest_path(path: &[Direction]) -> Vec<Direction> {
        let mut nested = Vec::new();

        for direction in path {
            match direction {
                Up => nested.extend([Up, Down]),
                Down => nested.extend([Down, Up]),
                Left => nested.extend([Left, Up, Down, Right]),
                Right => nested.extend([Right, Up, Down, Left]),
            }
        }

        nested
    }

    fn run(
        mut konami: ResMut<Konami>,
        mut events: ResMut<Events>,
        state: Res<GameState>,
        time: Res<Time>,
    ) {
        if !konami.enabled || *state != GameState::Playing || events.has::<PlayerMoved>() {
            return;
        }

        konami.timer += time.delta();

        if konami.timer < KONAMI_INTERVAL {
            return;
        }

        konami.timer = Duration::ZERO;

        if konami.nest_path_index == konami.nest_path.len() {
            konami.nest_index += 1;
            konami.nest_path = Self::nest_path(&konami.nest_path);
            konami.nest_path_index = 0;

            return;
        }

        let direction = konami.nest_path[konami.nest_path_index];

        konami.last_pressed.push_back(direction);

        if konami.last_pressed.len() > MAX_KONAMI_HISTORY {
            konami.last_pressed.pop_front();
        }

        events.send(ButtonPressed::new(direction, 0));
        konami.nest_path_index += 1;
    }
}

impl Plugin for KonamiPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Konami::new(vec![
            Key::Up,
            Key::Up,
            Key::Down,
            Key::Down,
            Key::Left,
            Key::Right,
            Key::Left,
            Key::Right,
            Key::Char('b'),
            Key::Char('a'),
            Key::Enter,
        ]))
        .add_system(Self::get_code)
        .add_system(Self::run);
    }
}

// --- Main ---

/// (floor, wall, [player_up, player_down, player_left, player_right],
/// [button_up, button_down, button_left, button_right], goal)
const CHARACTERS: (char, char, [char; 4], [char; 4], char) =
    ('.', '#', ['^', 'v', '<', '>'], ['w', 'a', 's', 'd'], '*');

const ROOM: &'static str = "\
#########
#...^...#
#..<*>..#
#...v...#
##.######
#...#...#
#...#.#.#
#.....#@#
#########";

/// Shows the path to the buttons, where you end up at the goal facing up.
const PATH_TO_BUTTONS: [Direction; 22] = [
    Up, Up, Left, Up, Up, Left, Up, Up, Right, Up, Up, Up, Right, Up, Up, Up, Up, Right, Up, Up,
    Left, Up,
];

const ROOM_ROW_LENGTH: usize = 4;

const ROOM_NUMBER: usize = 5;

const KONAMI_INTERVAL: Duration = Duration::from_millis(200);

const MAX_KONAMI_HISTORY: usize = 20;

fn main() -> io::Result<()> {
    App::new()
        .set_frame_duration(Duration::from_millis(10))
        .add_plugin(StartupPlugin::<ROOM_NUMBER>)
        .add_plugin(InputPlugin)
        .add_plugin(LogicPlugin)
        .add_plugin(RenderPlugin)
        .add_plugin(KonamiPlugin)
        .run()
}
