*** Settings ***
Documentation     The Planning view: every slot's tracks, the queue, Reshuffle and New game.
Resource          ../resources/common.resource
Suite Setup       Run Keywords    Start RinkDJ    AND    Go To    planning
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Test Cases ***
Every Track Shows Whether It Played, Plays, Comes Next Or Waits
    [Tags]    DC-07
    Text Should Be    plan-home-0    ✓ Goal Horn Anthem
    Text Should Be    plan-home-2    › Top Shelf
    Text Should Be    plan-pause-4    ▶ Blue Line Blues
    Text Should Be    plan-pause-6    · Zamboni Dreams
    Take Screenshot    planning

Clicking A Track Makes It Next
    [Tags]    DC-07
    Click    plan-pause-7
    Engine State Should Be    slots.2.next    7
    Text Should Be    plan-pause-7    › Overtime Heart

Clicking A Played Track Un-grays It
    [Tags]    DC-07
    Click    plan-home-0
    Engine State Should Be    slots.0.tracks.0.st    w
    Text Should Be    plan-home-0    · Goal Horn Anthem

Clicking A Queue Track Plays It
    [Tags]    DC-07
    Click    queue-3
    Engine State Should Be    now.kind    queue
    Engine State Should Be    now.i    3

Reshuffle Keeps Every Track
    [Tags]    DC-07
    Click    btn-reshuffle
    ${n}=    Engine State    slots.2.tracks
    Length Should Be    ${n}    12

New Game Asks For A Second Click
    [Tags]    DC-07
    Click    btn-newgame
    Text Should Be    btn-newgame    Click again: new game
    Sleep    0.3s
    Engine State Should Be    score.home    2
    Click    btn-newgame
    Engine State Should Be    score.home    0
    Text Should Be    sb-home-score    0
    Text Should Be    plan-home-0    › Goal Horn Anthem
    Text Should Be    btn-newgame    New game
