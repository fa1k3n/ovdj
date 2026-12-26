*** Settings ***
Documentation     The desktop app as a whole on OVCP, against a real ovdj-engine (fake audio, demo clips): keys while
...               typing, the server's address, the look, text shown as text, a change from another OVCP client and the
...               automation port.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Keys Do Nothing While Typing
    [Tags]    DC-24    DC-37
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    Go To    sessions
    Type Into    team-home-name    Norrby
    Press Key    F1
    Press Key    Space
    Press Key    Escape
    Sleep    0.5s
    OVCP Log Should Not Contain    → PLAY
    OVCP Log Should Not Contain    → STOP
    OVCP Log Should Not Contain    → PAUSE
    Type Into    team-home-name    ${EMPTY}

Text Is Shown As Text
    [Tags]    DC-13    SE-16
    Go To    sessions
    Type Into    session-name    <i>U16</i> & co
    Click    btn-saveas
    OVCP Log Should Contain    → SESSION SAVE "<i>U16</i> & co"
    Text Should Be    session-current    <i>U16</i> & co
    Text Should Be    session-0-name    <i>U16</i> & co
    Item Property Should Be    session-0-name    textFormat    PlainText
    Type Into    team-home-name    Testby HC
    Type Into    team-away-name    <b>Bold</b> IF
    Click    btn-teams
    OVCP Log Should Contain    AWAYNAME "<b>Bold</b> IF"
    Text Should Be    team-away-name    <b>Bold</b> IF
    Click    session-0-delete
    Click    session-0-delete
    Should Not Be Visible    session-0

A Change From Another OVCP Client Shows Within A Second
    [Tags]    DC-14
    Go To    in-game
    Text Should Be    ovcp-score-home    0
    ${reply}=    Other Client Sends    MATCH SET HOME 3
    Should Start With    ${reply}    202
    Text Should Be    ovcp-score-home    3    timeout=1s
    ${reply}=    Other Client Sends    MATCH SET HOMENAME "Lakeside HC" HOMECODE LHC
    Should Start With    ${reply}    202
    Text Should Be    ovcp-score-homecode    LHC    timeout=1s
    ${reply}=    Other Client Sends    MATCH SET HOME 0
    Text Should Be    ovcp-score-home    0    timeout=1s

Every Skin Can Be Chosen And Is Remembered
    [Tags]    DC-10
    Go To Setup    look
    FOR    ${skin}    IN    dark    light
        Choose Skin    ${skin}
        Go To    planning
        Take Screenshot    ${skin}
        Go To Setup    look
    END
    Choose Skin    light
    Restart The Client
    Client Setting Should Be    skin    light

Every View Has The Same Frame
    [Tags]    DC-57
    FOR    ${view}    IN    planning    tracks    sessions    settings    in-game
        Click    ovcp-nav-${view}
        Should Be Visible    view-${view}
        Text Should Be    ovcp-conn    Connected
        Text Should Be    ovcp-nav-settings    Setup
        # the score is In-game's alone (#168)
        IF    "${view}" == "in-game"
            Should Be Visible    ovcp-score
        ELSE
            Should Not Be Visible    ovcp-score
        END
        Take Screenshot    look-${view}
    END

Full Screen Goes On And Off And Is Remembered
    [Tags]    DC-57
    Client Setting Should Be    fullScreen    false
    Click    full-screen
    Client Setting Should Be    fullScreen    true
    Restart The Client
    Client Setting Should Be    fullScreen    true
    # Esc stops the music and leaves it as it is
    Press Key    Escape    item=ovcp-ingame
    Client Setting Should Be    fullScreen    true
    Click    ovcp-nav-tracks
    Client Setting Should Be    fullScreen    true
    Press Key    F11    item=view-tracks
    Client Setting Should Be    fullScreen    false

Setup Is In Tabs And Opens On The One Last Open
    [Tags]    DC-85
    Go To    settings
    FOR    ${tab}    IN    server    sound    game    venues    deck    controller    spotify    look
        Click    setup-tab-${tab}
        Should Be Visible    setup-${tab}
        Take Screenshot    setup-${tab}
    END
    Should Not Be Visible    setup-server
    # what is typed and not sent is still there after a look at another tab
    Click    setup-tab-server
    Type Into    server-url    not.sent
    Click    setup-tab-sound
    Click    setup-tab-server
    Text Should Be    server-url    not.sent
    # the arrow keys go along the row
    Press Key    Right    item=setup-tab-server
    Should Be Visible    setup-sound
    Should Be Visible    standby-ask
    Go To    planning
    Go To    settings
    Should Be Visible    setup-sound
    Restart The Client
    Go To    settings
    Should Be Visible    setup-sound

A Dot Says Which Tab Has Something Wrong
    [Tags]    DC-85
    Go To Setup    server
    FOR    ${tab}    IN    server    game    venues    deck    controller    spotify    look
        Should Not Be Visible    setup-wrong-${tab}
    END
    Type Into    server-url    127.0.0.1:1
    Click    btn-connect
    Should Be Visible    setup-wrong-server
    # what only the server knows is not guessed at while it is away
    Should Not Be Visible    setup-wrong-sound
    ${addr}=    OVCP Address
    Type Into    server-url    ${addr}
    Click    btn-connect
    Client Should Be Connected    timeout=10s
    Should Not Be Visible    setup-wrong-server

Cover Art Can Be Switched Off And Is Remembered
    [Tags]    DC-11
    Go To Setup    look
    Click    toggle-covers
    Client Setting Should Be    covers    false
    Restart The Client
    Client Setting Should Be    covers    false

With Cover Art Off No Cover Is Drawn
    [Tags]    DC-11
    [Teardown]    Run Keywords    Turn Covers On    AND    Screenshot If Failed
    Stop Client
    Start Client    --ovcp-terminal
    Client Should Be Connected    timeout=10s
    Client Setting Should Be    covers    false
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    OVCP Send    LOADBG 1-20 pause/warmup-mix
    OVCP Send    PLAY 1-20
    # the shortcuts and what plays, by their names
    Go To    in-game
    Text Should Contain    ovcp-pad-song-1-60    Rock
    Item Property Should Be    ovcp-pad-cover-1-60    visible    false
    Item Property Should Be    ovcp-pad-cover-1-60    source    ${EMPTY}
    Item Property Should Be    ovcp-pad-cover-1-20    visible    false
    Item Property Should Be    ovcp-np-cover    visible    false
    Text Should Contain    ovcp-np-title    Warmup
    Take Screenshot    covers-off-in-game
    Go To    tracks
    Click    media-song-0
    Should Not Be Visible    edit-cover
    Take Screenshot    covers-off-media
    Go To    planning
    Take Screenshot    covers-off-set-list
    OVCP Send    STOP 1-20 MIX 0

The Server's Address Can Be Changed And Is Remembered
    [Tags]    DC-16    DC-41
    Go To Setup    server
    Type Into    server-url    127.0.0.1:1
    Click    btn-connect
    Client Should Be Disconnected
    Client Setting Should Be    ovcp    127.0.0.1:1
    Text Should Contain    server-status    Connecting to 127.0.0.1:1
    ${addr}=    OVCP Address
    Type Into    server-url    ${addr}
    Click    btn-connect
    Client Should Be Connected    timeout=10s
    Client Setting Should Be    ovcp    ${addr}
    Text Should Contain    server-status    Connected to ${addr}
    # --ovcp is for one run; the setting stays
    Restart The Client
    Client Setting Should Be    ovcp    ${addr}

Only This Computer Can Drive The Client
    [Tags]    DC-15
    Automation Should Refuse Other Addresses

*** Keywords ***
Turn Covers On
    Go To Setup    look
    Click    toggle-covers
    Client Setting Should Be    covers    true

Restart The Client
    Stop Client
    Start Client
    Client Should Be Connected

Choose Skin
    [Documentation]    Clicks again if the click missed: right after Go To the view can still be moving (flaky on CI).
    [Arguments]    ${skin}
    Wait Until Keyword Succeeds    10s    0.5s    Click And Check Skin    ${skin}

Click And Check Skin
    [Arguments]    ${skin}
    Click    skin-${skin}
    Client Setting Should Be    skin    ${skin}    1s
