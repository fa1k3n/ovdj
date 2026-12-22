*** Settings ***
Documentation     The Stream Deck in the desktop app (#81, requirements/04-sd-stream-deck.md): the app drives the deck itself,
...               with keys from its own view of a real ovdj, and presses that go out on its own RCP connection.
...               The deck is a fake one in memory (PUCKSPIN_DECK_DEVICE=fake); the automation port presses its keys and
...               writes their pictures. What the client sent is read from its RCP terminal's log.
Resource          ../resources/common.resource
Suite Setup       Start Puckspin With RCP
Suite Teardown    Stop Puckspin
Test Teardown     Screenshot If Failed

*** Keywords ***
Start Puckspin With RCP
    Start RCP Server
    Start Client
    Client Should Be Connected
    RCP Should Be Connected

Deck Should Be Ready
    Stream Deck Should Be    enabled    true
    Stream Deck Should Be    deck    true
    Stream Deck Should Be    rcp    true    timeout=10s

*** Test Cases ***
The Stream Deck Is Off By Default
    [Tags]    SD-12
    Go To Setup    deck
    Text Should Be    deck-status    Off
    Client Setting Should Be    deck    False
    Stream Deck Should Be    enabled    false
    Stream Deck Should Be    keys    []

Turning The Stream Deck On Shows The Server's Lanes On Its Keys
    [Tags]    SD-02    SD-11    SD-12    SD-14
    Go To Setup    deck
    Click    toggle-deck
    Client Setting Should Be    deck    True
    Deck Should Be Ready
    Text Should Be    deck-status    Stream Deck ready
    Text Should Be    status-deck    Deck
    # the lanes of a normal match, by channel, the highest layer first
    Deck Key Should Be    0    label    Home goal
    Deck Key Should Be    0    sub    Nothing cued
    Deck Key Should Be    8    label    Stop music
    Deck Key Should Be    23    label    New game
    Take Screenshot    deck-settings    item=toggle-deck
    Deck Pictures    deck-on

A Key Press Goes Out On The App's Own Connection
    [Tags]    SD-11    SD-13    SD-14
    ${reply}=    Other Client Sends    LOADBG 1-60 goals/rock-the-rink
    Should Start With    ${reply}    202
    Deck Key Should Be    0    sub    Cued · Rock The Rink
    Press Deck Key    0
    RCP Log Should Contain    → PLAY 1-60${SPACE}${SPACE}\[REQ
    Deck Key Should Be    0    lit    true
    Deck Key Should Be    11    label    Home goal
    Deck Key Should Be    12    label    Rock The Rink
    Deck Pictures    deck-playing
    Press Deck Key    0
    RCP Log Should Contain    → STOP 1-60 MIX 800
    Deck Key Should Be    0    lit    false    timeout=5s

Announce On The Deck Ducks Every Channel
    [Tags]    SD-13
    # on and off: a setting; held is the default
    Go To Setup    deck
    Click    deck-announce-toggle
    Press Deck Key    10
    RCP Log Should Contain    → MIXER 1 DUCK 0.20 300
    RCP Log Should Contain    → MIXER 2 DUCK 0.20 300
    Deck Key Should Be    10    label    Announcing
    Press Deck Key    10
    RCP Log Should Contain    → MIXER 1 DUCK 1.0 800
    Deck Key Should Be    10    label    Announce

Announce Is Held
    [Tags]    SD-20
    Go To Setup    deck
    Click    deck-announce-hold
    Client Setting Should Be    deckAnnounce    hold
    Deck Key Should Be    10    sub    Hold · to 20%
    Press Deck Key    10    hold=1s
    Deck Key Should Be    10    label    Announce
    Deck Key Should Be    10    lit    false
    Take Screenshot    deck-announce-hold    item=deck-announce-hold
    Click    deck-announce-toggle
    Client Setting Should Be    deckAnnounce    toggle
    Click    deck-announce-hold

The Score Needs A Two-second Hold
    [Tags]    SD-06    SD-15
    Deck Key Should Be    18    big    0–0
    Press Deck Key    16    hold=0.5s
    Sleep    2.5s
    Deck Key Should Be    18    big    0–0
    Press Deck Key    16    hold=2.4s
    RCP Log Should Contain    → MATCH SET HOME 1
    Deck Key Should Be    18    big    1–0

The Keys Follow A Change From Another Screen
    [Tags]    SD-14    SD-17    SD-18
    ${reply}=    Other Client Sends    LANE SET 1-50 COLOR #aa3311 ICON trophy
    Should Start With    ${reply}    202
    Deck Key Should Be    1    color    \#aa3311
    Deck Key Should Be    1    icon    trophy
    ${reply}=    Other Client Sends    LANE ADD 2-40 "Air horn" PAD ON
    Should Start With    ${reply}    202
    Deck Key Should Be    24    label    Air horn

Every Deck Size Has Its Own Layout, Set In Setup
    [Tags]    SD-22    SD-23
    Go To Setup    deck
    Plug In Deck Model    mini
    Stream Deck Should Be    model    mini
    # the Mini's standard keys: three pads, then Stop music, Announce, Stop now
    Deck Key Should Be    0    label    Home goal
    Deck Key Should Be    3    label    Stop music
    Deck Key Should Be    4    label    Announce
    Deck Key Should Be    5    label    Stop now
    Text Should Contain    deck-model-mini    ●
    Click    deck-edit-5
    Text Should Contain    deck-edit-hint    Stop now
    Click    deck-fn-pause
    Deck Key Should Be    5    label    Pause
    # dragged onto another key, they trade places
    Drag    deck-edit-4    deck-edit-0
    Deck Key Should Be    0    label    Announce
    # the pad keys take the pads in their order
    Deck Key Should Be    1    label    Home goal
    Deck Key Should Be    4    label    Penalty
    Take Screenshot    deck-editor    item=deck-grid
    Deck Pictures    deck-mini
    # the XL keeps its own
    Click    deck-model-xl
    Text Should Be    deck-edit-0    Shortcut
    Plug In Deck Model    xl
    Deck Key Should Be    8    label    Stop music
    Click    deck-model-mini
    Click    deck-reset
    Plug In Deck Model    mini
    Deck Key Should Be    5    label    Stop now
    Plug In Deck Model    xl

The Deck's Skin And Brightness Are The App's Settings
    [Tags]    SD-07    SD-12
    Go To Setup    deck
    Click    deck-skin-solarized-dark
    Click    deck-bright-50
    Stream Deck Should Be    skin    solarized-dark
    Stream Deck Should Be    brightness    50
    Client Setting Should Be    deckSkin    solarized-dark
    Client Setting Should Be    deckBrightness    50
    Deck Pictures    deck-solarized-dark

The Setting Is Remembered, And No Other Program Is Started
    [Tags]    SD-12
    Stop Client
    Start Client
    Client Should Be Connected
    Deck Should Be Ready
    Stream Deck Should Be    skin    solarized-dark
    # the deck is the app's own: no helper process next to it
    ${children}=    Client Child Processes
    Should Be Empty    ${children}

Without The Server Every Key Is Gray And Does Nothing
    [Tags]    SD-11
    Stop RCP Server
    Stream Deck Should Be    rcp    false    timeout=10s
    Deck Key Should Be    11    sub    Not connected
    Deck Key Should Be    0    press    false
    Start RCP Server
    Stream Deck Should Be    rcp    true    timeout=15s
    Deck Key Should Be    0    press    true

A Deck That Is Not Found Has A Dot On Its Tab
    [Tags]    DC-85
    Go To Setup    deck
    Should Not Be Visible    setup-wrong-deck
    Unplug The Deck
    Should Be Visible    setup-wrong-deck
    Text Should Be    deck-status    No Stream Deck plugged in
    Take Screenshot    setup-deck-gone
    Plug In Deck Model    xl
    Deck Should Be Ready
    Should Not Be Visible    setup-wrong-deck

Turning The Stream Deck Off Lets It Go
    [Tags]    SD-12
    Go To Setup    deck
    Click    toggle-deck
    Stream Deck Should Be    enabled    false
    Stream Deck Should Be    keys    []
    Text Should Be    deck-status    Off
    Client Setting Should Be    deck    False
