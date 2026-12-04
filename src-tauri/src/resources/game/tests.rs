use super::{game_title, is_game_path};

#[test]
fn programs_in_game_folders_are_games() {
    for path in [
        r"D:\SteamLibrary\steamapps\common\Skyrim Special Edition\SkyrimSE.exe",
        r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
        r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe",
        r"C:\Program Files (x86)\GOG Galaxy\Games\Witcher 3\bin\x64\witcher3.exe",
        r"C:\Riot Games\VALORANT\live\VALORANT.exe",
        r"C:\XboxGames\Forza Horizon 5\Content\ForzaHorizon5.exe",
        "/home/me/.local/share/Steam/steamapps/common/Hades/Hades",
        "Z:/home/me/.steam/steam/steamapps/common/Elden Ring/Game/eldenring.exe",
    ] {
        assert!(is_game_path(path), "{path}");
    }
}

#[test]
fn launchers_wallpaper_engine_and_runtimes_are_not_games() {
    for path in [
        r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe",
        r"C:\Program Files (x86)\Steam\steam.exe",
        r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
        r"C:\Riot Games\Riot Client\RiotClientServices.exe",
        "/home/me/.steam/steam/steamapps/common/Proton 9.0/files/bin/wine64-preloader",
        "/home/me/.steam/steam/steamapps/common/SteamLinuxRuntime_sniper/pressure-vessel/bin/pv-adverb",
        r"C:\Program Files\Spark\spark.exe",
        r"C:\Windows\System32\notepad.exe",
    ] {
        assert!(!is_game_path(path), "{path}");
    }
}

#[test]
fn a_game_is_named_after_its_program() {
    assert_eq!(
        game_title(r"D:\SteamLibrary\steamapps\common\Skyrim\SkyrimSE.exe"),
        "SkyrimSE"
    );
    assert_eq!(game_title("/games/steamapps/common/Hades/Hades"), "Hades");
    assert_eq!(game_title(r"C:\Games\GAME.EXE"), "GAME");
    assert_eq!(game_title(""), "Game");
}

#[cfg(windows)]
#[test]
fn only_full_screen_states_count() {
    use super::windows::{screen_of, Screen};
    use windows::Win32::UI::Shell::{
        QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    assert_eq!(screen_of(QUNS_RUNNING_D3D_FULL_SCREEN), Screen::Exclusive);
    assert_eq!(screen_of(QUNS_BUSY), Screen::Busy);
    for state in [
        QUNS_ACCEPTS_NOTIFICATIONS,
        QUNS_PRESENTATION_MODE,
        QUNS_QUIET_TIME,
    ] {
        assert_eq!(screen_of(state), Screen::Normal);
    }
}
