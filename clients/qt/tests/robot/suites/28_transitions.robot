*** Settings ***
Documentation     The pages move when they are changed (#236), and take presses all the while. Other suites run without.
Resource          ../resources/common.resource
Suite Setup       Start Moving
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start Moving
    Start RCP Server
    Start Client    --rcp-terminal    --animate
    RCP Should Be Connected
    RCP Send    LOADBG 1-60 goals/rock-the-rink
    Text Should Be    rcp-pad-song-1-60    Rock The Rink

*** Test Cases ***
A Goal Never Waits For A Page
    [Tags]    DC-104
    Go To    sessions
    # the shortcuts are still on their way in when the press comes
    Click    rcp-nav-in-game
    Click    rcp-pad-1-60
    Text Should Contain    rcp-pad-state-1-60    PLAYING
    Item Property Should Be    rcp-ingame    entering    1
    # and In-game still goes out when Esc is pressed on the next page
    Click    rcp-nav-sessions
    Press Key    Escape
    RCP Log Should Contain    → STOP 1-60 MIX 800
    Should Be Visible    view-sessions
    Should Not Be Visible    rcp-ingame

Back And Forth In A Hurry
    [Tags]    DC-104
    RCP Send    LOADBG 1-60 goals/rock-the-rink
    FOR    ${n}    IN RANGE    6
        Click    rcp-nav-planning
        Click    rcp-nav-in-game
    END
    Should Be Visible    rcp-ingame
    Item Property Should Be    rcp-ingame    entering    1
    Click    rcp-nav-planning
    Should Be Visible    view-planning
    Should Not Be Visible    rcp-ingame
    Click    rcp-nav-in-game
    Press Key    F1    item=rcp-ingame
    Text Should Contain    rcp-pad-state-1-60    PLAYING
