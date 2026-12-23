*** Settings ***
Documentation     The pages move when they are changed (#236), and take presses all the while. Other suites run without.
Resource          ../resources/common.resource
Suite Setup       Start Moving
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start Moving
    Start OVCP Server
    Start Client    --ovcp-terminal    --animate
    OVCP Should Be Connected
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    Text Should Be    ovcp-pad-song-1-60    Rock The Rink

*** Test Cases ***
A Goal Never Waits For A Page
    [Tags]    DC-104
    Go To    sessions
    # the shortcuts are still on their way in when the press comes
    Click    ovcp-nav-in-game
    Click    ovcp-pad-1-60
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    Item Property Should Be    ovcp-ingame    entering    1
    # and In-game still goes out when Esc is pressed on the next page
    Click    ovcp-nav-sessions
    Press Key    Escape
    OVCP Log Should Contain    → STOP 1-60 MIX 800
    Should Be Visible    view-sessions
    Should Not Be Visible    ovcp-ingame

Back And Forth In A Hurry
    [Tags]    DC-104
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    FOR    ${n}    IN RANGE    6
        Click    ovcp-nav-planning
        Click    ovcp-nav-in-game
    END
    Should Be Visible    ovcp-ingame
    Item Property Should Be    ovcp-ingame    entering    1
    Click    ovcp-nav-planning
    Should Be Visible    view-planning
    Should Not Be Visible    ovcp-ingame
    Click    ovcp-nav-in-game
    Press Key    F1    item=ovcp-ingame
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
