*** Settings ***
Documentation     The Stream Deck helper, rinkdj-deck (requirements/04-sd-stream-deck.md): the desktop app starts it with its
...               own RCP address when the Stream Deck setting is on, and stops it when the setting goes off and when the app
...               goes. Against a real rinkdj-rcp; no deck is plugged in, so the helper reports none (the keys themselves are
...               tested in the deck crate, deck/tests/rcp.rs).
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ With RCP
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Keywords ***
Start RinkDJ With RCP
    Start Engine
    Start RCP Server
    Start Client
    Client Should Be Connected
    RCP Should Be Connected

Helper Should Run And Be Connected
    Deck Helper Should Be    running    true
    Deck Helper Should Be    rcp    true    timeout=10s
    Deck Helper Should Be    deck    false

*** Test Cases ***
The Stream Deck Is Off By Default
    [Tags]    SD-12
    Go To    settings
    Text Should Be    deck-helper-status    Off
    Client Setting Should Be    deck    False
    Deck Helper Should Be    running    false

Turning The Stream Deck On Starts The Helper, Which Connects Over RCP
    [Tags]    SD-11    SD-12
    Go To    settings
    Click    toggle-deck
    Client Setting Should Be    deck    True
    Helper Should Run And Be Connected
    Text Should Be    deck-helper-status    Connected · no Stream Deck plugged in    timeout=10s
    ${pid}=    Deck Helper    pid
    ${cmd}=    Process Command Line    ${pid}
    Should Contain    ${cmd}    rinkdj-deck --rcp 127.0.0.1:
    Should Contain    ${cmd}    --exit-with-stdin
    Take Screenshot    deck-helper-settings    item=toggle-deck

The Deck's Skin And Brightness Go To Its Own Settings File
    [Tags]    SD-07    SD-12
    Go To    settings
    Click    deckhelper-skin-solarized-dark
    Click    deckhelper-bright-50
    Deck Helper Should Be    skin    solarized-dark
    Deck Helper Should Be    brightness    50
    Deck Helper Config Should Be    skin    solarized-dark
    Deck Helper Config Should Be    brightness    50

Quitting The App Stops The Helper, And The Setting Is Remembered
    [Tags]    SD-12
    ${pid}=    Deck Helper    pid
    Stop Client
    Process Should Be Gone    ${pid}
    Start Client
    Client Should Be Connected
    Helper Should Run And Be Connected

The Helper Does Not Outlive An App That Crashes
    [Tags]    SD-12
    Helper Should Run And Be Connected
    ${pid}=    Deck Helper    pid
    Kill Client
    Process Should Be Gone    ${pid}
    Start Client
    Client Should Be Connected
    Helper Should Run And Be Connected

A Helper That Stops By Itself Is Started Again
    [Tags]    SD-12
    ${pid}=    Deck Helper    pid
    Evaluate    os.kill(int(${pid}), signal.SIGKILL)    modules=os,signal
    Process Should Be Gone    ${pid}
    Deck Helper Should Be    rcp    true    timeout=10s
    ${again}=    Deck Helper    pid
    Should Not Be Equal    ${again}    ${pid}

Turning The Stream Deck Off Stops The Helper
    [Tags]    SD-12
    ${pid}=    Deck Helper    pid
    Go To    settings
    Click    toggle-deck
    Deck Helper Should Be    running    false
    Process Should Be Gone    ${pid}
    Text Should Be    deck-helper-status    Off
    Client Setting Should Be    deck    False
