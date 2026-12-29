//! Left-docked Accounts & Xbox Live Friends Drawer verification: unsigned
//! Microsoft sign-in guide, seeded official/offline badges, friends well bezel
//! geometry, active account switching, and logout from Settings -> 账号与安全.

use nsh_testing::Headless;

use crate::harness::{TestResult, acquire_session, start_desktop_app, tick_ms};

#[test]
fn microsoft_account_cards_guide_login_switch_and_logout_end_to_end() -> TestResult {
    let _session = acquire_session()?;
    let mut app = start_desktop_app()?;

    assert_unsigned_login_guide(&mut app)?;
    assert_unified_microsoft_login_modal_with_qr(&mut app)?;
    seed_accounts_and_friends()?;

    app.press("text:档案")?;
    app.settle();
    tick_ms(&mut app, 600)?;

    assert_account_badges_and_friends_stack(&app)?;
    assert_friends_well_bezel_geometry(&app)?;
    assert_switch_active_account_and_logout(&mut app)?;
    Ok(())
}

fn assert_unsigned_login_guide(app: &mut Headless) -> TestResult {
    app.press("text:档案")?;
    app.settle();

    let header_title = app
        .screen()
        .layout("text:账号与好友")?
        .ok_or("Left-docked Accounts & Friends drawer must render `账号与好友` title")?;
    assert!(
        header_title.bounds.origin.x.0 < 300.0,
        "AccountsDrawer must dock on the LEFT edge of the window (got title x={:.1}pt)",
        header_title.bounds.origin.x.0
    );
    assert!(
        app.screen().layout("text:登录微软正版账号")?.is_some()
            && app.screen().layout("text:尚未登录微软正版账号")?.is_some()
            && app.screen().layout("label:关闭账号抽屉")?.is_some(),
        "Unsigned drawer must show Microsoft official sign-in guidance"
    );
    assert!(
        app.screen().layout("label:账号列表标签")?.is_none()
            && app.screen().layout("label:正版登录标签")?.is_none()
            && app.screen().layout("text:添加离线账号")?.is_none()
            && app.screen().layout("text:关闭")?.is_none(),
        "Drawer must remove top search/tabs, bottom footer bar, and auto-offline creation"
    );

    app.press("label:关闭账号抽屉")?;
    tick_ms(app, 300)
}

fn assert_unified_microsoft_login_modal_with_qr(app: &mut Headless) -> TestResult {
    // Seed a deterministic waiting Device Code challenge so headless UI tests verify
    // the real ISO/IEC 18004 QR code + verification code modal without live Microsoft IO.
    let seeded = ore_nsh_bridge::seed_login_challenge_for_test(
        "ORE7-K9Q2",
        "https://www.microsoft.com/link",
    )?;
    assert_eq!(
        seeded.verification_uri_complete.as_deref(),
        Some("https://www.microsoft.com/link")
    );
    assert!(
        seeded.qr_size.unwrap_or(0) >= 21 && seeded.qr_modules.is_some(),
        "Seeded login challenge must generate a valid QR matrix"
    );

    // 1. Triggering sign-in from the left Accounts Drawer must close the drawer and open
    //    the single unified MicrosoftLoginDialog with QR code + spaced verification code + manual browser button.
    app.press("text:档案")?;
    app.settle();
    app.press("text:登录微软正版账号")?;
    app.settle();
    tick_ms(app, 120)?;
    let code_box = app.screen().layout("label:微软一次性验证码 ORE7-K9Q2")?;
    assert!(
        app.screen().layout("label:微软登录二维码")?.is_some()
            && code_box
                .as_ref()
                .is_some_and(|node| node.bounds.size.width.0 >= 220.0)
            && app.screen().layout("text:打开验证网页")?.is_some()
            && app.screen().layout("text:复制验证码")?.is_some()
            && app.screen().layout("text:取消登录")?.is_some(),
        "Unified MicrosoftLoginDialog must render pixel QR code, spaced device code cells, manual browser button, and copy button; code_box={code_box:?}, texts={:?}",
        app.screen().texts()
    );
    app.press("text:取消登录")?;
    tick_ms(app, 260)?;
    assert!(
        app.screen().layout("label:微软登录二维码")?.is_none(),
        "Cancelling MicrosoftLoginDialog must close the modal cleanly"
    );

    // 2. Triggering sign-in directly from Settings -> `账号与安全` opens the exact same modal
    //    (and never renders the removed `首选微软登录通道` or `打开账号与好友抽屉` controls).
    let _ = ore_nsh_bridge::seed_login_challenge_for_test(
        "ORE7-K9Q2",
        "https://www.microsoft.com/link",
    )?;
    app.press("text:设置")?;
    app.settle();
    app.press("label:账号与安全")?;
    app.settle();
    assert!(
        app.screen().layout("text:首选微软登录通道")?.is_none()
            && app.screen().layout("text:打开账号与好友抽屉")?.is_none()
            && app.screen().layout("text:登录微软正版账号")?.is_some(),
        "Settings -> `账号与安全` must expose only the unified Microsoft login entry"
    );
    app.press("text:登录微软正版账号")?;
    app.settle();
    tick_ms(app, 120)?;
    assert!(
        app.screen().layout("label:微软登录二维码")?.is_some()
            && app
                .screen()
                .layout("label:微软一次性验证码 ORE7-K9Q2")?
                .is_some(),
        "Settings -> `账号与安全` login button must open the same unified QR code MicrosoftLoginDialog"
    );
    app.press("text:取消登录")?;
    tick_ms(app, 260)?;
    app.press("text:首页")?;
    app.settle();
    Ok(())
}

fn seed_accounts_and_friends() -> TestResult {
    let _offline_acc = ore_nsh_bridge::seed_offline_account_for_test("OfflineDev")?;
    let alex = ore_nsh_bridge::seed_account_for_test("AlexOfficial")?;
    let alex_uuid = uuid::Uuid::parse_str(&alex.id)?;

    ore_nsh_bridge::seed_xbox_friends_for_test(
        alex_uuid,
        vec![
            ore_domain::XboxFriend {
                xuid: "253540001".to_owned(),
                gamertag: "ZiMin7541".to_owned(),
                display_name: "ZiMin7541".to_owned(),
                gamerpic_url: None,
                presence_state: ore_domain::XboxPresenceState::Online,
                presence_text: "在线".to_owned(),
                is_favorite: true,
            },
            ore_domain::XboxFriend {
                xuid: "253540002".to_owned(),
                gamertag: "alphapanpan".to_owned(),
                display_name: "alphapanpan".to_owned(),
                gamerpic_url: None,
                presence_state: ore_domain::XboxPresenceState::Offline,
                presence_text: "离线".to_owned(),
                is_favorite: false,
            },
            ore_domain::XboxFriend {
                xuid: "253540003".to_owned(),
                gamertag: "RikYTonE".to_owned(),
                display_name: "RikYTonE".to_owned(),
                gamerpic_url: None,
                presence_state: ore_domain::XboxPresenceState::Offline,
                presence_text: "离线".to_owned(),
                is_favorite: false,
            },
        ],
    )?;
    Ok(())
}

fn assert_account_badges_and_friends_stack(app: &Headless) -> TestResult {
    assert!(
        app.screen().layout("text:登录微软正版账号")?.is_none(),
        "Sign-in button must be hidden once an official Microsoft account is logged in"
    );
    let alex_card = app
        .screen()
        .layout("label:账号卡片 AlexOfficial")?
        .ok_or("missing top account row for AlexOfficial")?;
    assert!(
        !app.screen().texts().iter().any(|t| t.contains("（你）")),
        "Account drawer must not display `（你）` suffix"
    );
    assert!(
        app.screen().layout("text:注销登录")?.is_none(),
        "Account logout button must live in Settings -> 账号与安全, not inside the Account Drawer"
    );
    assert!(
        app.screen()
            .layout("label:正版玩家徽标 AlexOfficial")?
            .is_some()
            && app
                .screen()
                .layout("label:离线玩家徽标 OfflineDev")?
                .is_some(),
        "Official account must show gold `正版玩家` badge and offline account must show black-white `离线玩家` badge"
    );

    let online_header = app
        .screen()
        .layout("text:在线 (1)")?
        .ok_or("missing Bedrock green folder header `在线 (1)`")?;
    let offline_header = app
        .screen()
        .layout("text:离线 (2)")?
        .ok_or("missing Bedrock gray folder header `离线 (2)`")?;
    let online_friend = app
        .screen()
        .layout("label:好友行 ZiMin7541")?
        .ok_or("missing online Xbox friend row `ZiMin7541`")?;
    let online_more = app
        .screen()
        .layout("label:复制好友代号 ZiMin7541")?
        .ok_or("missing flush Bedrock `⋮` action cell on `ZiMin7541`")?;
    let offline_friend = app
        .screen()
        .layout("label:好友行 alphapanpan")?
        .ok_or("missing offline Xbox friend row `alphapanpan`")?;

    assert!(
        (online_friend.bounds.size.height.0 - online_more.bounds.size.height.0).abs() <= 6.0,
        "Friend row right `⋮` action button must fill the full row height flush without a nested inner box (row_h={:.1}, btn_h={:.1})",
        online_friend.bounds.size.height.0,
        online_more.bounds.size.height.0
    );
    assert!(
        alex_card.bounds.origin.y.0 < online_header.bounds.origin.y.0
            && online_header.bounds.origin.y.0 < online_friend.bounds.origin.y.0
            && online_friend.bounds.origin.y.0 < offline_header.bounds.origin.y.0
            && offline_header.bounds.origin.y.0 < offline_friend.bounds.origin.y.0,
        "Layout must stack cleanly: top user account -> `在线 (1)` -> online friend -> `离线 (2)` -> offline friend"
    );
    Ok(())
}

fn assert_friends_well_bezel_geometry(app: &Headless) -> TestResult {
    let fixed_top = app
        .screen()
        .layout("label:固定顶部账号区域")?
        .ok_or("missing pinned top user account section")?;
    let friends_well = app
        .screen()
        .layout("label:好友列表滚动容器")?
        .ok_or("missing framed scrollable friends cavity")?;
    assert!(
        fixed_top.bounds.origin.y.0 + fixed_top.bounds.size.height.0
            <= friends_well.bounds.origin.y.0 + 2.0,
        "Pinned user account block must sit above the scrollable friends cavity"
    );
    let well_bottom = friends_well.bounds.origin.y.0 + friends_well.bounds.size.height.0;
    assert!(
        (well_bottom - 792.0).abs() <= 4.0,
        "Framed friends cavity must preserve the 8px Bedrock bottom surround bezel (expected ~792pt), got bottom={well_bottom:.1}pt"
    );
    assert!(
        friends_well.bounds.origin.x.0 >= 6.0 && friends_well.bounds.origin.x.0 <= 12.0,
        "Framed friends cavity must preserve the 8px Bedrock left surround bezel, got x={:.1}pt",
        friends_well.bounds.origin.x.0
    );
    assert!(
        friends_well.bounds.size.width.0 <= 390.0,
        "Narrowed left drawer friends cavity must stay compact (<= 390pt), got {:.1}pt",
        friends_well.bounds.size.width.0
    );
    Ok(())
}

fn assert_switch_active_account_and_logout(app: &mut Headless) -> TestResult {
    app.press("label:切换到 OfflineDev")?;
    app.settle();
    app.press("label:关闭账号抽屉")?;
    tick_ms(app, 300)?;
    assert!(
        app.screen().layout("text:OfflineDev")?.is_some(),
        "Home profile button must reflect switched active account `OfflineDev`"
    );

    app.press("text:设置")?;
    app.settle();
    app.press("label:账号与安全")?;
    app.settle();
    assert!(
        app.screen()
            .layout("label:设置页账号项 AlexOfficial")?
            .is_some()
            && app
                .screen()
                .layout("label:设置页账号项 OfflineDev")?
                .is_some(),
        "Settings -> 账号与安全 must list all signed-in accounts with logout controls"
    );
    app.press("label:注销登录 OfflineDev")?;
    app.settle();
    app.press("label:注销登录 AlexOfficial")?;
    app.settle();
    app.press("text:首页")?;
    app.settle();
    assert!(
        app.screen().layout("text:档案")?.is_some(),
        "Logging out all accounts from Settings must restore Home profile button to `档案`"
    );
    Ok(())
}
