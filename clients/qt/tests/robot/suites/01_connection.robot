*** Settings ***
Documentation     The desktop client and the engine: connecting, reconnecting, the engine's address.
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Client Shows The Engine's Game
    [Tags]    DC-01    DC-02    DC-05
    Text Should Be    status-engine    Engine
    Text Should Be    sb-home-short    NOR
    Text Should Be    sb-away-short    HAM
    Text Should Be    sb-home-score    2
    Text Should Be    sb-away-score    1
    Text Should Be    sb-period    Period 2
    Text Should Be    sb-clock    12:47
    Text Should Be    np-title    Blue Line Blues
    Text Should Contain    footer-session    Demo
    Should Not Be Visible    offline-banner
    Take Screenshot    in-game

The Client Reconnects When The Engine Comes Back
    [Tags]    DC-02
    Stop Engine
    Client Should Be Disconnected
    Should Be Visible    offline-banner
    Text Should Be    status-engine    Engine offline
    Start Engine    demo=False
    Client Should Be Connected    timeout=15s
    Should Not Be Visible    offline-banner
    Text Should Be    status-engine    Engine
    Text Should Be    sb-home-score    2
    Connect Controller

After A Crash Nothing Plays Until Play Is Pressed
    [Tags]    SE-17    DC-02
    Controller Sends    {"cmd":"play_slot","slot":"pen"}
    Engine State Should Be    now.paused    false
    ${start}=    Engine State    now.pos
    ${until}=    Evaluate    ${start} + 4
    ${before}=    Engine Message Should Reach    tick    pos    ${until}    timeout=10s
    Kill Engine
    Client Should Be Disconnected
    Start Engine    demo=False
    Client Should Be Connected    timeout=15s
    Connect Controller
    Engine State Should Be    now.id    pen
    Engine State Should Be    now.paused    true
    Text Should Be    btn-pause    Play
    ${saved}=    Engine State    now.pos
    Should Be True    ${saved} > ${start}    the playhead was saved while it played
    Should Be True    ${before} - ${saved} < 3.5    and saved close to where it was
    Engine State Should Stay    now.pos    ${saved}    during=1s
    Engine Message Should Be    tick    pos    ${saved}
    Click    btn-pause
    Text Should Be    btn-pause    Pause
    Engine State Should Be    now.paused    false

The Engine's Address Can Be Changed And Is Remembered
    [Tags]    DC-02
    Go To    settings
    Type Into    engine-url    127.0.0.1:1
    Click    btn-connect
    Client Should Be Disconnected
    Client Setting Should Be    engine    ws://127.0.0.1:1/ws
    ${addr}=    Engine Address
    Type Into    engine-url    ${addr}
    Click    btn-connect
    Client Should Be Connected    timeout=10s
    Client Setting Should Be    engine    ws://${addr}/ws
    Text Should Contain    engine-status    Connected to ws://${addr}/ws

Only This Computer Can Drive The Client
    [Tags]    DC-15
    Automation Should Refuse Other Addresses
