*** Settings ***
Documentation     OV DJ Engine is gone (#404): this computer offers to play a few songs of its own disk on its own sound card, says clearly that it
...               does, and that the box is back. The sound goes to no real card here: the songs are played by the clock.
Resource          ../resources/common.resource
Suite Setup       Start With Emergency Songs
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Emergency Songs
    Start OVCP Server
    Choose Emergency Songs    Home Goal    Between Periods    ~Gone Song    Warm Ice
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    Resize Window    1366    768
    Should Be Visible    ovcp-ingame

*** Test Cases ***
The Emergency Songs Are Chosen In Setup
    [Tags]    DC-142
    Should Not Be Visible    local-bar
    Go To Setup    sound
    Text Should Be    local-song-0    Between Periods${SPACE*2}✕
    Text Should Be    local-song-1    Gone Song (not there)${SPACE*2}✕
    Text Should Be    local-goal-song    Home Goal${SPACE*2}✕
    Scroll    headphones-status    -30
    Wait Until Still    local-try
    Take Screenshot    local-setup
    # tried here, while the box is there
    Click    local-try
    Text Should Be    local-try    Stop
    Should Not Be Visible    local-bar
    Click    local-try
    Text Should Be    local-try    Try it

Play Locally Is Offered When The Box Is Gone, And Stops Only On A Press
    [Tags]    DC-141    DC-143
    Go To    in-game
    Stop OVCP Server
    Text Should Contain    ovcp-offline    Offline — reconnecting
    # not for a moment's trouble on the network
    Should Not Be Visible    local-bar
    Should Be Visible    local-bar    8s
    Text Should Contain    local-head    OV DJ Engine has been gone for 0:0
    Take Screenshot    local-offered
    Click    local-goal
    Text Should Be    local-head    THIS COMPUTER PLAYS: Home Goal
    Take Screenshot    local-plays
    # a goal song is over when it is; the break songs go on, past one that is not there
    Text Should Contain    local-head    OV DJ Engine has been gone    5s
    Click    local-break
    Text Should Be    local-head    THIS COMPUTER PLAYS: Warm Ice    8s
    Text Should Be    local-head    THIS COMPUTER PLAYS: Between Periods    5s
    # every view has it
    Go To    planning
    Should Be Visible    local-bar
    Go To    in-game
    # the box is back: told, and nothing stops by itself
    Start OVCP Server
    Text Should Contain    local-head    OV DJ Engine is back. This computer still plays    10s
    Take Screenshot    local-back
    Text Should Be    local-head    OV DJ Engine is back. This computer still plays Warm Ice    8s
    Click    local-stop
    Should Not Be Visible    local-bar

Esc Stops What This Computer Plays Too
    [Tags]    DC-141
    Go To Setup    sound
    Click    local-try
    Text Should Be    local-try    Stop
    Press Key    Escape
    Text Should Be    local-try    Try it
