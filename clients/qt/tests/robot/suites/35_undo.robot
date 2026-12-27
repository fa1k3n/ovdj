*** Settings ***
Documentation     The Set list's undo, a cut that is healed, and what Delete says it does (#315).
Resource          ../resources/common.resource
Suite Setup       Start Set List
Suite Teardown    Stop OV DJ Desktop
Test Setup        Two Songs On Penalty
Test Teardown     Screenshot If Failed

*** Keywords ***
Start Set List
    Start OVCP Server
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    Go To    planning
    Click    plan-view-timeline

Two Songs On Penalty
    FOR    ${lane}    IN    1-40    1-30
        FOR    ${i}    IN RANGE    6
            OVCP Send    CLEAR ${lane} PLAN 1
        END
    END
    OVCP Send    LOADBG 1-40 goals/rock-the-rink
    OVCP Send    LOADBG 1-40 pause/organ-loop
    Should Be Visible    tl-1-40-song-2
    Should Not Be Visible    tl-1-40-song-3
    # opened anew, there is nothing to undo
    Go To    tracks
    Go To    planning
    Should Be Visible    tl-1-40-song-2
    Text Should Be    plan-undo    Nothing to undo
    Text Should Be    plan-redo    Nothing to redo
    # both songs in sight
    Click    tl-1-40-0-bar
    Click    tl-whole

Undo
    Press Key    Z    ctrl    item=timeline

Redo
    Press Key    Z    ctrl+shift    item=timeline

The Crossfade Is Over
    [Arguments]    ${cut}    ${long}
    Wait Until Keyword Succeeds    3s    0.1s    It Lies Over    ${cut}    ${long}

It Lies Over
    [Arguments]    ${cut}    ${long}
    ${x}=    Get Property    tl-1-40-song-2    x
    ${way}=    Get Property    tl-1-40-song-2-way    width
    ${now}=    Get Property    tl-1-40-0    width
    Should Be True    abs(${x} + ${way} / 2 - ${cut}) < 1.5 and abs(${now} - ${long}) < 1.5

*** Test Cases ***
Each Kind Of Edit Is Undone And Done Again
    [Tags]    DC-126
    ${a}=    Get Property    tl-1-40-song-1    text
    # a crossfade, and a longer one
    Drag    tl-tool-mix    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Text Should Be    plan-undo    Undo: Crossfade (Ctrl+Z)
    Click    tl-1-40-song-2-join-more
    Text Should Be    tl-1-40-song-2-join    Crossfade 2.1 s
    Undo
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Undo
    Text Should Be    tl-1-40-1    Organ Loop
    Text Should Be    plan-undo    Nothing to undo
    Redo
    Redo
    Text Should Be    tl-1-40-song-2-join    Crossfade 2.1 s
    Text Should Be    plan-redo    Nothing to redo
    Take Screenshot    undo
    # by the buttons
    Click    plan-undo
    Click    plan-undo
    Text Should Be    tl-1-40-1    Organ Loop
    # a delay
    Drag    tl-tool-delay    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Delay 1 s
    Text Should Be    plan-redo    Nothing to redo
    Undo
    Text Should Be    tl-1-40-1    Organ Loop
    # a trim
    Drag    tl-1-40-song-1-end    tl-1-40-song-1
    Text Should Be    plan-undo    Undo: Trim (Ctrl+Z)
    Undo
    Text Should Be    tl-1-40-song-1    ${a}
    # and one undone as soon as it is let go
    Drag    tl-1-40-song-1-end    tl-1-40-song-1
    Undo
    Text Should Be    plan-redo    Redo: Trim (Ctrl+Shift+Z)
    Text Should Be    tl-1-40-song-1    ${a}
    # a cut
    Click    tl-scissors
    Click    tl-1-40-song-1
    Text Should Be    tl-1-40-0    Rock The Rink → Rock The Rink
    Click    tl-arrow
    Undo
    Text Should Be    tl-1-40-0    Rock The Rink
    Text Should Be    tl-1-40-song-1    ${a}
    # a song to another lane
    Drag    tl-1-40-song-2    tl-1-30
    Text Should Be    tl-1-30-0    Organ Loop
    Undo
    Text Should Be    tl-1-40-1    Organ Loop
    Should Not Be Visible    tl-1-30-song-1
    # one taken away
    Click    tl-1-40-song-1
    Press Key    Delete    item=timeline
    Text Should Be    tl-1-40-0    Organ Loop
    Undo
    Text Should Be    tl-1-40-0    Rock The Rink
    Text Should Be    tl-1-40-1    Organ Loop

A Lane Is Put Back
    [Tags]    DC-126
    ${y}=    Get Property    tl-1-40    y
    Drag    tl-1-40-title    tl-1-60-title
    Text Should Be    plan-undo    Undo: Move lane (Ctrl+Z)
    ${there}=    Get Property    tl-1-40    y
    Should Not Be Equal    ${y}    ${there}
    Undo
    Item Property Should Be    tl-1-40    y    ${y}
    Redo
    Item Property Should Be    tl-1-40    y    ${there}
    Undo
    Item Property Should Be    tl-1-40    y    ${y}

A Lane Comes Back From Another Bus, With What Was Done To It Before
    [Tags]    DC-126
    Click    plan-view-covers
    OVCP Send    LANE ADD 2-20 "New sound" LOOP ON
    OVCP Send    LOADBG 2-20 goals/away-horn
    OVCP Send    LOADBG 2-20 goals/rock-the-rink
    Click    plan-2-20-1
    Press Key    Delete    item=plan-2-20-1
    Should Not Be Visible    plan-2-20-1
    Text Should Be    plan-undo    Undo: Remove (Ctrl+Z)
    Drag    plan-2-20-head    plan-1-30-head
    Should Not Be Visible    plan-2-20
    Text Should Be    plan-undo    Undo: Move lane (Ctrl+Z)
    # pressed at once, one after the other
    Press Key    Z    ctrl    item=view-planning
    Press Key    Z    ctrl    item=view-planning
    Text Should Be    plan-undo    Nothing to undo
    Text Should Be    plan-group-2    Effects
    Should Be Visible    plan-2-5
    Should Be Visible    plan-2-5-1
    Press Key    Z    ctrl+shift    item=view-planning
    Press Key    Z    ctrl+shift    item=view-planning
    Text Should Be    plan-redo    Nothing to redo
    Should Not Be Visible    plan-2-5
    Click    plan-view-timeline

A Song That Plays Is Not Changed By An Undo
    [Tags]    DC-126
    Drag    tl-tool-mix    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    OVCP Send    PLAY 1-40
    Should Be Visible    tl-1-40-playing
    Undo
    Text Should Contain    toast    Penalty plays: undo when it has stopped
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Should Be Visible    tl-1-40-playing
    OVCP Send    STOP 1-40 MIX 0
    Should Not Be Visible    tl-1-40-playing
    Undo
    Text Should Be    tl-1-40-1    Organ Loop

Nor Is A Lane That Plays By Space, Or Has Another Mix That Plays
    [Documentation]    #342: only a song that played for the arena was left alone, so with Space the lane changed while it was heard.
    [Tags]    DC-126
    Drag    tl-tool-mix    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Press Key    Space    item=timeline
    Text Should Be    tl-play    Pause
    Undo
    Text Should Contain    toast    Penalty plays: undo when it has stopped
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Text Should Be    plan-undo    Undo: Crossfade (Ctrl+Z)
    Text Should Be    tl-play    Pause
    Press Key    Space    item=timeline
    Text Should Be    tl-play    Play
    Undo
    Text Should Be    tl-1-40-1    Organ Loop
    # the redo, by the arrow; it is there still after it was refused
    Press Key    Space    item=timeline
    Text Should Be    tl-play    Pause
    Wait Until Keyword Succeeds    8s    0.3s    Should Not Be Visible    toast
    Click    plan-redo
    Text Should Contain    toast    Penalty plays: redo when it has stopped
    Should Be Visible    tl-1-40-1
    Text Should Be    plan-redo    Redo: Crossfade (Ctrl+Shift+Z)
    Press Key    Space    item=timeline
    Text Should Be    tl-play    Play
    Click    plan-redo
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Undo
    Text Should Be    tl-1-40-1    Organ Loop
    Text Should Be    plan-undo    Nothing to undo
    # its first song plays for the arena, and the undo is of the second
    Drag    tl-1-40-song-2-end    tl-1-40-song-2
    Text Should Be    plan-undo    Undo: Trim (Ctrl+Z)
    OVCP Send    PLAY 1-40
    Should Be Visible    tl-1-40-playing
    Wait Until Keyword Succeeds    8s    0.3s    Should Not Be Visible    toast
    Click    plan-undo
    Text Should Contain    toast    Penalty plays: undo when it has stopped
    Text Should Be    plan-undo    Undo: Trim (Ctrl+Z)
    OVCP Send    STOP 1-40 MIX 0
    Should Not Be Visible    tl-1-40-playing
    Undo
    Text Should Be    plan-undo    Nothing to undo

It Ends Where Another Screen Changed The Lane
    [Tags]    DC-126
    Drag    tl-tool-mix    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    OVCP Send    LOADBG 1-40 goals/away-horn
    Should Be Visible    tl-1-40-song-3
    Undo
    Text Should Contain    toast    Penalty was changed from elsewhere: there is nothing to undo
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Text Should Be    plan-undo    Nothing to undo

A Crossfade Lies Over The Cut, And Taken Away The Cut Is Where It Was
    [Documentation]    #341: it was left of the cut, and taking it away left the cut where the crossfade had begun.
    [Tags]    DC-132
    ${a}=    Get Property    tl-1-40-song-1    text
    Click    tl-scissors
    Click    tl-1-40-song-1
    Text Should Be    tl-1-40-0    Rock The Rink → Rock The Rink
    Click    tl-arrow
    # near, so that a second is seen
    Pinch    tl-1-40-strip    3    0.28
    ${cut}=    Get Property    tl-1-40-song-2    x
    ${long}=    Get Property    tl-1-40-0    width
    ${one}=    Get Property    tl-1-40-song-1    text
    ${two}=    Get Property    tl-1-40-song-2    text
    Drag And Hold    tl-tool-mix    tl-1-40-song-2    0.02
    Item Property Should Be    tl-1-40-band    visible    true
    Wait Until Still    tl-1-40-band
    Take Screenshot    cut-held
    ${band}=    Get Property    tl-1-40-band    x
    ${wide}=    Get Property    tl-1-40-band    width
    ${mix}=    Get Property    tl-1-40-0    x
    Should Be True    abs(${band} + ${wide} / 2 - ${mix} - ${cut}) < 1.5
    Let Go    tl-1-40-song-2    0.02
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    OVCP Log Should Contain    MIX 2000 PAST 1000 1000 PLAN 2 REPLACE
    Take Screenshot    cut-crossfade
    The Crossfade Is Over    ${cut}    ${long}
    # longer, to both sides
    Click    tl-1-40-song-2-join-more
    Text Should Be    tl-1-40-song-2-join    Crossfade 2.1 s
    The Crossfade Is Over    ${cut}    ${long}
    Drag    tl-1-40-song-2-way-edge    tl-1-40-song-1    0.9
    Text Should Not Contain    tl-1-40-song-2-join    2.1 s
    The Crossfade Is Over    ${cut}    ${long}
    Take Screenshot    cut-longer
    # to the bin: the cut is where it was
    Drag And Hold    tl-1-40-song-2-join    tl-1-40-strip
    Carry    tl-bin
    Let Go    tl-bin
    Text Should Be    tl-1-40-song-2-join    Cut
    Text Should Be    tl-1-40-song-1    ${one}
    Text Should Be    tl-1-40-song-2    ${two}
    Item Property Should Be    tl-1-40-song-2-join    tip    Delete: one song again
    # with one of its songs taken away the other has its part again
    Drag    tl-tool-mix    tl-1-40-song-2    0.02
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Click    tl-1-40-song-2
    Press Key    Delete    item=timeline
    Text Should Be    tl-1-40-1    Organ Loop
    Text Should Be    tl-1-40-song-1    ${one}
    Undo
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Undo
    Undo
    Undo
    Undo
    Undo
    Undo
    Text Should Be    tl-1-40-0    Rock The Rink
    Text Should Be    tl-1-40-song-1    ${a}
    Pinch    tl-1-40-strip    0.3333    0.28

A Cut Is Healed, And Delete Says So
    [Tags]    DC-127
    ${a}=    Get Property    tl-1-40-song-1    text
    # what Delete does, at each step from a crossfade to two songs
    Drag    tl-tool-mix    tl-1-40-song-1
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Item Property Should Be    tl-1-40-song-2-join    tip    Delete: a clean cut, with no gap
    Click    tl-1-40-song-2-join
    Press Key    Delete    item=timeline
    Text Should Be    tl-1-40-song-2-join    Cut
    Item Property Should Be    tl-1-40-song-2-join    tip    Delete: two songs, each with a press of its own
    # cut in the middle of the mix, and healed: the mix is as it was
    Click    tl-scissors
    Click    tl-1-40-song-1
    Text Should Be    tl-1-40-0    Rock The Rink → Rock The Rink → Organ Loop
    Click    tl-arrow
    Item Property Should Be    tl-1-40-song-2-join    tip    Delete: one song again
    Click    tl-1-40-song-2-join
    Take Screenshot    heal
    Press Key    Delete    item=timeline
    Text Should Be    tl-1-40-0    Rock The Rink → Organ Loop
    Text Should Be    tl-1-40-song-1    ${a}
    Text Should Be    plan-undo    Undo: One song again (Ctrl+Z)
    # one that was trimmed is not healed
    Undo
    Text Should Be    tl-1-40-0    Rock The Rink → Rock The Rink → Organ Loop
    Drag Along    tl-1-40-song-1-end    0.1    -4
    Item Property Should Be    tl-1-40-song-2-join    tip    Delete: two songs, each with a press of its own
    Click    tl-1-40-song-2-join
    Press Key    Delete    item=timeline
    Text Should Be    tl-1-40-1    Rock The Rink → Organ Loop
