use super::parse::*;

#[test]
fn processor_use_comes_from_the_change_in_ticks() {
    let before = cpu_ticks("cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 1 2 3 4\n").unwrap();
    assert_eq!(before, (800, 1000), "idle and iowait count as idle");
    let now = cpu_ticks("cpu  200 0 200 1400 200 0 0 0 0 0\n").unwrap();
    assert_eq!(cpu_percent(before, now), 20.0);
    assert_eq!(cpu_percent(now, now), 0.0, "no time passed");
    assert_eq!(cpu_ticks("intr 1 2 3\n"), None);
}

#[test]
fn memory_used_is_what_is_not_available() {
    let text =
        "MemTotal:       16000000 kB\nMemFree:         1000000 kB\nMemAvailable:    6000000 kB\n";
    assert_eq!(memory(text), Some((10_000_000 * 1024, 16_000_000 * 1024)));
    assert_eq!(
        memory("MemTotal: 100 kB\nMemFree: 40 kB\n"),
        Some((60 * 1024, 100 * 1024)),
        "older kernels have no MemAvailable"
    );
    assert_eq!(memory("MemFree: 1 kB\n"), None);
}

#[test]
fn disk_activity_counts_whole_disks_only() {
    let text = "   8       0 sda 10 0 100 0 5 0 50 0 0 0 0\n   8       1 sda1 10 0 100 0 5 0 50 0 0 0 0\n   7       0 loop0 1 0 999 0 1 0 999 0 0 0 0\n 259       0 nvme0n1 1 0 10 0 1 0 20 0 0 0 0\n";
    let disks = vec!["sda".to_owned(), "nvme0n1".to_owned()];
    assert_eq!(disk_bytes(text, &disks), (110 * 512, 70 * 512));
    for name in ["sda", "nvme0n1", "vda", "mmcblk0"] {
        assert!(counted_disk(name), "{name}");
    }
    for name in ["loop0", "ram0", "zram0", "sr0", "dm-0", "md0"] {
        assert!(!counted_disk(name), "{name}");
    }
}

#[test]
fn network_counts_every_interface_but_loopback() {
    let text = "Inter-|   Receive                                                |  Transmit\n face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n    lo: 5000 1 0 0 0 0 0 0 5000 1 0 0 0 0 0 0\n  eth0: 1000 1 0 0 0 0 0 0 300 1 0 0 0 0 0 0\n wlan0: 500 1 0 0 0 0 0 0 200 1 0 0 0 0 0 0\n";
    assert_eq!(network_bytes(text), (1500, 500));
    assert_eq!(rate(1000, 3000, 2.0), 1000);
    assert_eq!(rate(3000, 1000, 2.0), 0, "a counter that went back");
    assert_eq!(rate(0, 1000, 0.0), 0);
}

#[test]
fn nvidia_smi_gives_the_first_card() {
    assert_eq!(
        nvidia_line("NVIDIA GeForce RTX 3060, 37, 2048, 12288\nOther, 1, 1, 1\n"),
        Some((
            "NVIDIA GeForce RTX 3060".to_owned(),
            37.0,
            2048 * 1024 * 1024,
            12288 * 1024 * 1024
        ))
    );
    assert_eq!(nvidia_line("No devices were found\n"), None);
    assert_eq!(nvidia_line(""), None);
}

#[test]
fn video_card_use_is_its_busiest_engine() {
    let instances = [
        ("pid_10_luid_0x0_0xC2A8_phys_0_eng_0_engtype_3D", 30.0),
        ("pid_20_luid_0x0_0xC2A8_phys_0_eng_0_engtype_3D", 25.0),
        (
            "pid_10_luid_0x0_0xC2A8_phys_0_eng_3_engtype_VideoDecode",
            40.0,
        ),
        ("pid_30_luid_0x0_0x0001_phys_0_eng_0_engtype_3D", 10.0),
        ("not an engine", 99.0),
    ];
    assert_eq!(
        gpu_engines_percent(instances),
        55.0,
        "two processes on the same 3D engine add up"
    );
    assert_eq!(
        gpu_engines_percent([("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 180.0)]),
        100.0
    );
    assert_eq!(gpu_engines_percent(std::iter::empty()), 0.0);
}

#[cfg(windows)]
#[test]
fn this_computer_can_be_read() {
    let first = super::platform::read().expect("first reading");
    assert!(first.memory_total > 0 && first.memory_used <= first.memory_total);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let second = super::platform::read().expect("second reading");
    assert!((0.0..=100.0).contains(&second.cpu_percent));
    if let Some(gpu) = second.gpu_percent {
        assert!((0.0..=100.0).contains(&gpu));
    }
    assert!(second.disk_total.unwrap_or(1) > 0);
}
