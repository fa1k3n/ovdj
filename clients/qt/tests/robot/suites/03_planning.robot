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

Reshuffle During A Goal Song Keeps What Comes Back
    [Tags]    DC-07
    # Issue 7: break music plays, a goal interrupts it, and Reshuffle must not change what comes back.
    Controller Sends    {"cmd":"play_slot","slot":"pause"}
    ${i}=    Engine State    now.i
    ${title}=    Engine State    slots.2.tracks.${i}.t
    Controller Sends    {"cmd":"play_slot","slot":"home"}
    Engine State Should Be    now.id    home
    ${order}=    Engine State    slots.2.tracks
    Click    btn-reshuffle
    Engine State Should Change    slots.2.tracks    ${order}
    ${i}=    Engine State    resume.i
    Engine State Should Be    slots.2.tracks.${i}.t    ${title}
    ${next}=    Engine State    slots.2.next
    Should Not Be Equal As Integers    ${next}    ${i}
    Go To    in-game
    Text Should Contain    np-resume    ${title}
    # leave the game as the next tests expect it, also when this one fails
    [Teardown]    Run Keywords    Screenshot If Failed    AND    Go To    planning
    ...    AND    Controller Sends    {"cmd":"score","team":"home","delta":-1}
    ...    AND    Controller Sends    {"cmd":"panic"}

Reshuffle Keeps Every Track
    [Tags]    DC-07
    Click    btn-reshuffle
    ${n}=    Engine State    slots.2.tracks
    Length Should Be    ${n}    12

New Game Asks For A Second Click
    [Tags]    DC-07
    Click    btn-newgame
    Text Should Be    btn-newgame    Click again: new game
    Engine State Should Stay    score.home    2    during=0.3s
    Click    btn-newgame
    Engine State Should Be    score.home    0
    Text Should Be    sb-home-score    0
    Text Should Be    plan-home-0    › Goal Horn Anthem
    Text Should Be    btn-newgame    New game
