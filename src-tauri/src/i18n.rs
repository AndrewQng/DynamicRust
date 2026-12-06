#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Vi,
    Zh,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "vi" | "vi-vn" => Self::Vi,
            "zh" | "zh-cn" | "zh-hans" => Self::Zh,
            _ => Self::En,
        }
    }
}

pub struct Strings {
    pub app_name: &'static str,
    pub mute: &'static str,
    pub source_media: &'static str,
    pub source_fallback: &'static str,
    pub now_playing: &'static str,
    pub ready_title: &'static str,
    pub playing_windows: &'static str,
    pub ready_sub: &'static str,

    pub studio_title: &'static str,
    pub tab_engine: &'static str,
    pub tab_glass: &'static str,
    pub tab_island: &'static str,

    pub trim_ram: &'static str,
    pub auto: &'static str,
    pub target_fps_title: &'static str,
    pub hit_test_title: &'static str,
    pub ram_mode_title: &'static str,
    pub ram_mode_sub: &'static str,
    pub ram_ultra: &'static str,
    pub ram_balanced: &'static str,
    pub ram_perf: &'static str,
    pub anim_speed_title: &'static str,
    pub vsync_title: &'static str,
    pub vsync_sub: &'static str,
    pub pill_uncap: &'static str,
    pub pill_vsync: &'static str,
    pub pill_no_anim: &'static str,
    pub pill_smooth: &'static str,
    pub pill_fps: &'static str,
    pub font_render_title: &'static str,
    pub font_render_sub: &'static str,
    pub sharp_crisp: &'static str,
    pub sharp_smooth: &'static str,
    pub sharp_native: &'static str,
    pub font_family_title: &'static str,
    pub font_family_sub: &'static str,
    pub font_scale_title: &'static str,
    pub font_weight_title: &'static str,

    pub preset_liquid: &'static str,
    pub preset_crystal: &'static str,
    pub preset_frosted: &'static str,
    pub preset_smoked: &'static str,
    pub glass_opacity_title: &'static str,
    pub specular_title: &'static str,
    pub shadow_title: &'static str,
    pub ambient_title: &'static str,
    pub ambient_sub: &'static str,
    pub accent_title: &'static str,
    pub accent_sub: &'static str,

    pub language_title: &'static str,
    pub language_sub: &'static str,
    pub align_title: &'static str,
    pub align_sub: &'static str,
    pub align_taskbar: &'static str,
    pub align_left: &'static str,
    pub align_center: &'static str,
    pub align_right: &'static str,
    pub hover_open_title: &'static str,
    pub hover_open_sub: &'static str,
    pub hover_delay_title: &'static str,
    pub instant_collapse_title: &'static str,
    pub instant_collapse_sub: &'static str,
    pub auto_collapse_title: &'static str,
    pub auto_collapse_manual: &'static str,
    pub auto_collapse_sub: &'static str,
    pub scale_title: &'static str,
    pub clock_title: &'static str,
    pub clock_sub: &'static str,
    pub clock_shown: &'static str,
    pub clock_hidden: &'static str,
    pub sys_stats_title: &'static str,
    pub sys_stats_sub: &'static str,
    pub battery_title: &'static str,
    pub battery_sub: &'static str,
    pub privacy_dots_title: &'static str,
    pub privacy_dots_sub: &'static str,
    pub notif_title: &'static str,
    pub notif_sub: &'static str,
    pub notif_duration_title: &'static str,
    pub fullscreen_hide_title: &'static str,
    pub fullscreen_hide_sub: &'static str,
    pub ghost_mode_title: &'static str,
    pub ghost_mode_sub: &'static str,
    pub startup_title: &'static str,
    pub startup_sub: &'static str,
    pub audio_output_title: &'static str,
    pub audio_no_devices: &'static str,
    pub reset_title: &'static str,
    pub reset_sub: &'static str,
    pub reset_btn: &'static str,

    pub tray_toggle: &'static str,
    pub tray_studio: &'static str,
    pub tray_quit: &'static str,
}

const EN: Strings = Strings {
    app_name: "Rustamic",
    mute: "Mute",
    source_media: "MEDIA",
    source_fallback: "YOUTUBE / MEDIA",
    now_playing: "Now Playing",
    ready_title: "Ready for Music",
    playing_windows: "Playing on Windows",
    ready_sub: "Open YouTube, Spotify, or Edge to auto-connect",

    studio_title: "Rustamic Studio",
    tab_engine: "Engine & Font",
    tab_glass: "Liquid Glass",
    tab_island: "Island Behavior",

    trim_ram: "Trim RAM",
    auto: "Auto",
    target_fps_title: "Target Refresh Rate",
    hit_test_title: "Hit-Test Polling Rate",
    ram_mode_title: "RAM Mode",
    ram_mode_sub: "Auto idle working-set trim",
    ram_ultra: "Ultra-Low",
    ram_balanced: "Balanced",
    ram_perf: "Perf",
    anim_speed_title: "Animation Speed",
    vsync_title: "VSync & Motion",
    vsync_sub: "VSync locks tear-free native monitor Hz",
    pill_uncap: "Uncap",
    pill_vsync: "VSync",
    pill_no_anim: "No Anim",
    pill_smooth: "Smooth",
    pill_fps: "FPS",
    font_render_title: "Font Rendering",
    font_render_sub: "Native DirectWrite anti-aliasing",
    sharp_crisp: "Crisp",
    sharp_smooth: "Smooth",
    sharp_native: "Native",
    font_family_title: "Font Family",
    font_family_sub: "Built-in crisp typefaces",
    font_scale_title: "Font Size Scale",
    font_weight_title: "Font Weight",

    preset_liquid: "Liquid",
    preset_crystal: "Crystal",
    preset_frosted: "Frosted",
    preset_smoked: "Smoked",
    glass_opacity_title: "Glass Tint Opacity",
    specular_title: "Specular Rim & Sheen",
    shadow_title: "Soft Drop Shadow",
    ambient_title: "Ambient Album Glow",
    ambient_sub: "Tint glass subtly from active media artwork",
    accent_title: "Accent Color",
    accent_sub: "Visualizer, slider & highlights",

    language_title: "Language",
    language_sub: "Switch interface language instantly",
    align_title: "Island Position",
    align_sub: "Drag Island anywhere or pick preset",
    align_taskbar: "Taskbar",
    align_left: "Left",
    align_center: "Top",
    align_right: "Right",
    hover_open_title: "Hover to Auto-Open",
    hover_open_sub: "Expand smoothly when cursor enters pill",
    hover_delay_title: "Hover Open Delay",
    instant_collapse_title: "Instant Collapse on Leave",
    instant_collapse_sub: "Collapse immediately (0ms) when cursor leaves",
    auto_collapse_title: "Auto-Collapse Delay",
    auto_collapse_manual: "Manual collapse only",
    auto_collapse_sub: "Delay after leaving Island",
    scale_title: "Island Scale",
    clock_title: "Idle Clock",
    clock_sub: "Live clock inside collapsed pill",
    clock_shown: "Shown",
    clock_hidden: "Hidden",
    sys_stats_title: "CPU & RAM Telemetry",
    sys_stats_sub: "Zero-alloc Win32 load inside collapsed pill",
    battery_title: "Battery Indicator",
    battery_sub: "Show live laptop battery & charging in pill",
    privacy_dots_title: "Camera & Mic Privacy Dots",
    privacy_dots_sub: "Show green/orange indicator when Cam or Mic is active",
    notif_title: "Notification Island Popups",
    notif_sub: "Show Facebook, Instagram, Threads, Messenger & Windows alerts",
    notif_duration_title: "Notification Auto-Dismiss",
    fullscreen_hide_title: "Fullscreen Auto-Hide",
    fullscreen_hide_sub: "Hide automatically during fullscreen games & videos",
    ghost_mode_title: "Ghost Mode (Capture Hide)",
    ghost_mode_sub: "Hide Island from OBS, Discord share & screenshots",
    startup_title: "Start with Windows",
    startup_sub: "Launch Rustamic automatically on login",
    audio_output_title: "Audio Output",
    audio_no_devices: "No output devices found",
    reset_title: "Reset All Settings",
    reset_sub: "Restore default Rustamic configuration",
    reset_btn: "Reset",

    tray_toggle: "Show / Hide",
    tray_studio: "Settings",
    tray_quit: "Quit",
};

const VI: Strings = Strings {
    app_name: "Rustamic",
    mute: "Tắt tiếng",
    source_media: "NHẠC",
    source_fallback: "YOUTUBE / NHẠC",
    now_playing: "Đang phát",
    ready_title: "Sẵn sàng phát nhạc",
    playing_windows: "Đang phát trên Windows",
    ready_sub: "Mở YouTube, Spotify hoặc Edge để tự kết nối",

    studio_title: "Rustamic Studio",
    tab_engine: "Hiệu năng & Font",
    tab_glass: "Kính lỏng",
    tab_island: "Hành vi Island",

    trim_ram: "Dọn RAM",
    auto: "Tự động",
    target_fps_title: "Tần số quét mục tiêu",
    hit_test_title: "Tần số bắt chuột",
    ram_mode_title: "Chế độ RAM",
    ram_mode_sub: "Tự giải phóng RAM khi chờ",
    ram_ultra: "Siêu nhẹ",
    ram_balanced: "Cân bằng",
    ram_perf: "Hiệu năng",
    anim_speed_title: "Tốc độ chuyển động",
    vsync_title: "VSync & Hiệu ứng",
    vsync_sub: "VSync khóa mượt theo Hz màn hình",
    pill_uncap: "Mở khóa",
    pill_vsync: "VSync",
    pill_no_anim: "Tắt động",
    pill_smooth: "Mượt",
    pill_fps: "FPS",
    font_render_title: "Hiển thị chữ",
    font_render_sub: "Khử răng cưa DirectWrite gốc",
    sharp_crisp: "Sắc nét",
    sharp_smooth: "Mịn",
    sharp_native: "Mặc định",
    font_family_title: "Phông chữ",
    font_family_sub: "Chọn kiểu chữ hiển thị",
    font_scale_title: "Cỡ chữ",
    font_weight_title: "Độ đậm chữ",

    preset_liquid: "Thủy tinh",
    preset_crystal: "Pha lê",
    preset_frosted: "Kính mờ",
    preset_smoked: "Kính khói",
    glass_opacity_title: "Độ đục lớp kính",
    specular_title: "Viền sáng kính",
    shadow_title: "Đổ bóng mờ",
    ambient_title: "Ánh nền theo ảnh nhạc",
    ambient_sub: "Hòa màu & làm mờ ảnh bìa nhạc làm nền",
    accent_title: "Màu chủ đạo",
    accent_sub: "Sóng nhạc, thanh trượt & điểm nhấn",

    language_title: "Ngôn ngữ",
    language_sub: "Đổi ngôn ngữ giao diện ngay lập tức",
    align_title: "Vị trí Island",
    align_sub: "Kéo thả tự do mọi nơi hoặc chọn nhanh",
    align_taskbar: "Taskbar",
    align_left: "Trái",
    align_center: "Trên",
    align_right: "Phải",
    hover_open_title: "Rê chuột để tự mở",
    hover_open_sub: "Tự mở rộng mượt khi đưa chuột vào",
    hover_delay_title: "Độ trễ mở khi rê",
    instant_collapse_title: "Thu gọn ngay khi rời chuột",
    instant_collapse_sub: "Thu lại lập tức (0ms) khi chuột ra ngoài",
    auto_collapse_title: "Độ trễ tự thu gọn",
    auto_collapse_manual: "Chỉ thu gọn thủ công",
    auto_collapse_sub: "Chờ sau khi rời khỏi Island",
    scale_title: "Kích thước Island",
    clock_title: "Đồng hồ thu gọn",
    clock_sub: "Hiện giờ trực tiếp khi thu gọn",
    clock_shown: "Hiện",
    clock_hidden: "Ẩn",
    sys_stats_title: "Thông số CPU & RAM",
    sys_stats_sub: "Hiện tải CPU/RAM ngay trên thanh thu gọn",
    battery_title: "Hiển thị pin Laptop",
    battery_sub: "Hiện % pin & trạng thái sạc khi thu gọn",
    privacy_dots_title: "Chấm báo Camera & Mic",
    privacy_dots_sub: "Hiện chấm xanh/cam khi ứng dụng dùng Cam hoặc Mic",
    notif_title: "Thông báo kiểu Dynamic Island",
    notif_sub: "Hiện thông báo Facebook, Instagram, Threads, Messenger & Windows",
    notif_duration_title: "Tự ẩn thông báo sau",
    fullscreen_hide_title: "Tự ẩn khi Fullscreen",
    fullscreen_hide_sub: "Tự động ẩn khi chơi game hoặc xem phim toàn màn hình",
    ghost_mode_title: "Chế độ Ẩn danh (Ghost)",
    ghost_mode_sub: "Ẩn Island khỏi chia sẻ màn hình, OBS & ảnh chụp",
    startup_title: "Khởi động cùng Windows",
    startup_sub: "Tự động mở Rustamic khi bật máy",
    audio_output_title: "Thiết bị phát âm thanh",
    audio_no_devices: "Không tìm thấy loa / tai nghe",
    reset_title: "Khôi phục mặc định",
    reset_sub: "Đưa toàn bộ cài đặt Rustamic về ban đầu",
    reset_btn: "Đặt lại",

    tray_toggle: "Hiện / Ẩn",
    tray_studio: "Cài đặt",
    tray_quit: "Thoát",
};

const ZH: Strings = Strings {
    app_name: "Rustamic",
    mute: "静音",
    source_media: "媒体",
    source_fallback: "YOUTUBE / 媒体",
    now_playing: "正在播放",
    ready_title: "等待播放音乐",
    playing_windows: "正在 Windows 上播放",
    ready_sub: "打开 YouTube、Spotify 或 Edge 自动连接",

    studio_title: "Rustamic 设置",
    tab_engine: "性能与字体",
    tab_glass: "液态玻璃",
    tab_island: "灵动岛设置",

    trim_ram: "释放内存",
    auto: "自动",
    target_fps_title: "目标刷新率",
    hit_test_title: "悬停检测频率",
    ram_mode_title: "内存模式",
    ram_mode_sub: "空闲时自动释放内存",
    ram_ultra: "超低",
    ram_balanced: "均衡",
    ram_perf: "性能",
    anim_speed_title: "动画速度",
    vsync_title: "垂直同步与动效",
    vsync_sub: "垂直同步锁定显示器原生刷新率",
    pill_uncap: "不限帧",
    pill_vsync: "垂直同步",
    pill_no_anim: "无动画",
    pill_smooth: "流畅",
    pill_fps: "帧率",
    font_render_title: "字体渲染",
    font_render_sub: "原生 DirectWrite 抗锯齿",
    sharp_crisp: "清晰",
    sharp_smooth: "平滑",
    sharp_native: "原生",
    font_family_title: "字体样式",
    font_family_sub: "选择界面显示字体",
    font_scale_title: "字体缩放",
    font_weight_title: "字体粗细",

    preset_liquid: "液态",
    preset_crystal: "水晶",
    preset_frosted: "磨砂",
    preset_smoked: "烟熏",
    glass_opacity_title: "玻璃透明度",
    specular_title: "高光边框",
    shadow_title: "柔和阴影",
    ambient_title: "专辑封面氛围光",
    ambient_sub: "根据当前播放封面柔化背景光",
    accent_title: "主题强调色",
    accent_sub: "频谱、滑块与高亮颜色",

    language_title: "界面语言",
    language_sub: "即时切换应用界面语言",
    align_title: "灵动岛位置",
    align_sub: "随意拖动灵动岛或选择预设位置",
    align_taskbar: "任务栏",
    align_left: "左上",
    align_center: "顶部",
    align_right: "右上",
    hover_open_title: "悬停自动展开",
    hover_open_sub: "鼠标移入灵动岛时平滑展开",
    hover_delay_title: "悬停展开延迟",
    instant_collapse_title: "移出立即收起",
    instant_collapse_sub: "鼠标移出边界后立即收起 (0ms)",
    auto_collapse_title: "自动收起延迟",
    auto_collapse_manual: "仅手动收起",
    auto_collapse_sub: "鼠标移出后的等待时间",
    scale_title: "灵动岛缩放",
    clock_title: "待机时钟",
    clock_sub: "收起状态下显示实时时钟",
    clock_shown: "显示",
    clock_hidden: "隐藏",
    sys_stats_title: "CPU 与内存监控",
    sys_stats_sub: "在收起状态显示实时负载",
    battery_title: "电池电量显示",
    battery_sub: "在收起状态下显示笔记本电量与充电状态",
    privacy_dots_title: "相机与麦克风隐私指示点",
    privacy_dots_sub: "摄像头(绿)或麦克风(橙)启用时显示提示点",
    notif_title: "灵动岛消息通知",
    notif_sub: "弹出 Facebook、Instagram、Threads、Messenger 与系统通知",
    notif_duration_title: "通知自动消失时间",
    fullscreen_hide_title: "全屏自动隐藏",
    fullscreen_hide_sub: "全屏游戏或观看视频时自动隐藏灵动岛",
    ghost_mode_title: "隐身防录屏模式",
    ghost_mode_sub: "在录屏、共享屏幕和截图中隐藏灵动岛",
    startup_title: "开机自动启动",
    startup_sub: "登录 Windows 时自动运行 Rustamic",
    audio_output_title: "音频输出设备",
    audio_no_devices: "未找到音频输出设备",
    reset_title: "恢复默认设置",
    reset_sub: "将所有 Rustamic 设置恢复为默认",
    reset_btn: "重置",

    tray_toggle: "显示 / 隐藏",
    tray_studio: "设置",
    tray_quit: "退出",
};

pub fn tr(lang: Lang) -> &'static Strings {
    match lang {
        Lang::En => &EN,
        Lang::Vi => &VI,
        Lang::Zh => &ZH,
    }
}

pub fn target_fps_sub(lang: Lang, configured: u32, detected: u32) -> String {
    if configured == 0 {
        match lang {
            Lang::En => format!("Auto-matched to {detected}Hz monitor"),
            Lang::Vi => format!("Tự khớp màn hình {detected}Hz"),
            Lang::Zh => format!("自动匹配 {detected}Hz 显示器"),
        }
    } else {
        match lang {
            Lang::En => format!("Custom target: {configured}Hz (0 = Auto)"),
            Lang::Vi => format!("Tùy chỉnh: {configured}Hz (0 = Tự động)"),
            Lang::Zh => format!("自定义目标: {configured}Hz (0 = 自动)"),
        }
    }
}

pub fn hit_test_sub(lang: Lang, configured: u32, effective: u32) -> String {
    if configured == 0 {
        match lang {
            Lang::En => format!("Adaptive up to {effective}Hz near edge (0% idle CPU)"),
            Lang::Vi => format!("Tự động tới {effective}Hz khi rê chuột (0% CPU chờ)"),
            Lang::Zh => format!("靠近边缘自适应 {effective}Hz (空闲 0% CPU)"),
        }
    } else {
        match lang {
            Lang::En => format!("Custom active rate: {configured}Hz (0 = Auto)"),
            Lang::Vi => format!("Tùy chỉnh: {configured}Hz (0 = Tự động)"),
            Lang::Zh => format!("自定义检测率: {configured}Hz (0 = 自动)"),
        }
    }
}

pub fn anim_speed_sub(lang: Lang, speed: f32) -> String {
    match lang {
        Lang::En => format!("Spring snappiness ({speed:.2}x)"),
        Lang::Vi => format!("Độ nảy lò xo ({speed:.2}x)"),
        Lang::Zh => format!("弹性动画速度 ({speed:.2}x)"),
    }
}

pub fn font_scale_sub(lang: Lang, pct: f32) -> String {
    match lang {
        Lang::En => format!("DirectWrite vector scale ({pct:.0}%)"),
        Lang::Vi => format!("Tỷ lệ chữ vector ({pct:.0}%)"),
        Lang::Zh => format!("矢量字体缩放 ({pct:.0}%)"),
    }
}

pub fn font_weight_sub(lang: Lang, w: u16) -> String {
    match lang {
        Lang::En => format!("Stroke weight ({w})"),
        Lang::Vi => format!("Độ dày nét chữ ({w})"),
        Lang::Zh => format!("笔画粗细 ({w})"),
    }
}

pub fn glass_opacity_sub(lang: Lang, pct: f32) -> String {
    match lang {
        Lang::En => format!("Translucency balance ({pct:.0}%)"),
        Lang::Vi => format!("Cân bằng độ trong suốt ({pct:.0}%)"),
        Lang::Zh => format!("通透度平衡 ({pct:.0}%)"),
    }
}

pub fn specular_sub(lang: Lang, pct: f32) -> String {
    match lang {
        Lang::En => format!("Glass border highlight ({pct:.0}%)"),
        Lang::Vi => format!("Độ bóng cạnh viền ({pct:.0}%)"),
        Lang::Zh => format!("边缘高光强度 ({pct:.0}%)"),
    }
}

pub fn shadow_sub(lang: Lang, pct: f32) -> String {
    if pct <= 0.5 {
        match lang {
            Lang::En => "Off (no drop shadow)".to_string(),
            Lang::Vi => "Tắt (không có bóng)".to_string(),
            Lang::Zh => "已关闭 (无阴影)".to_string(),
        }
    } else {
        match lang {
            Lang::En => format!("Smooth diffused blur ({pct:.0}%)"),
            Lang::Vi => format!("Bóng mờ mịn không viền ({pct:.0}%)"),
            Lang::Zh => format!("柔和弥散阴影 ({pct:.0}%)"),
        }
    }
}

pub fn hover_delay_sub(lang: Lang, ms: u32) -> String {
    match lang {
        Lang::En => format!("Wait before expanding ({ms}ms)"),
        Lang::Vi => format!("Chờ trước khi mở ({ms}ms)"),
        Lang::Zh => format!("展开前等待时间 ({ms}ms)"),
    }
}

pub fn island_scale_sub(lang: Lang, pct: f32) -> String {
    match lang {
        Lang::En => format!("Crisp Direct2D vector zoom ({pct:.0}%)"),
        Lang::Vi => format!("Phóng to/thu nhỏ sắc nét ({pct:.0}%)"),
        Lang::Zh => format!("矢量清晰缩放 ({pct:.0}%)"),
    }
}

pub fn notif_duration_sub(lang: Lang, secs: u32) -> String {
    match lang {
        Lang::En => format!("Auto-dismiss notification banner after {secs}s"),
        Lang::Vi => format!("Tự bỏ qua banner thông báo sau {secs} giây"),
        Lang::Zh => format!("{secs} 秒后自动关闭通知横幅"),
    }
}
