*** Settings ***
Documentation     What is held and what is not in the Set list: a label at every zoom, the covers in the hand, a lane that plays (#316), and what the switches say (#317).
Resource          ../resources/common.resource
Suite Setup       Start With Songs
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Songs
    Start OVCP Server
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    OVCP Send    LOADBG 1-40 goals/rock-the-rink
    OVCP Send    LOADBG 1-40 pause/organ-loop AUTO MIX 2000
    OVCP Send    LOADBG 1-40 goals/away-horn AUTO
    OVCP Send    LOADBG 1-40 goals/rock-the-rink
    OVCP Send    LOADBG 1-60 goals/away-horn
    OVCP Send    LOADBG 1-30 goals/away-horn
    Go To    planning

Lane Stays
    [Arguments]    ${lane}    ${handle}    ${onto}    ${ghost}
    ${y}=    Get Property    ${lane}    y
    Drag And Hold    ${handle}    ${onto}
    Text Should Contain    toast    Penalty plays: stop it before you move it
    Should Not Be Visible    ${ghost}
    Let Go    ${onto}
    Sleep    0.3s
    Item Property Should Be    ${lane}    y    ${y}

*** Test Cases ***
A Crossfade Is Chosen By Its Label At The Smallest Zoom
    [Tags]    DC-62
    Click    plan-view-timeline
    Should Be Visible    tl-1-40-song-3
    FOR    ${i}    IN RANGE    30
        Click    tl-zoom-less
    END
    Take Screenshot    labels-small
    Click    tl-1-40-song-2-join
    Item Property Should Be    tl-1-40-song-2-join    on    true
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Take Screenshot    labels-chosen
    Click    tl-1-40-song-2-join-more
    Text Should Be    tl-1-40-song-2-join    Crossfade 2.1 s
    Press Key    Escape    item=timeline
    Item Property Should Be    tl-1-40-song-2-join    on    false
    Click    tl-1-40-song-3-join
    Item Property Should Be    tl-1-40-song-3-join    on    true
    Click    plan-view-covers

The Hand Holds The Cover
    [Tags]    DC-60    DC-62
    Drag And Hold    plan-1-40-1    plan-1-50
    Should Be Visible    plan-held-covers
    Should Not Be Visible    plan-held-name
    Take Screenshot    held-covers
    Press Key    Escape
    Let Go    plan-1-50
    Click    plan-view-timeline
    Click    tl-1-60-0-bar
    Drag And Hold    tl-1-60-0-bar    tl-1-50
    Should Be Visible    tl-held-covers
    Should Not Be Visible    tl-held-name
    Take Screenshot    held-timeline
    Press Key    Escape
    Let Go    tl-1-50
    Click    plan-view-covers

A Lane That Plays Does Not Move
    [Tags]    DC-61
    OVCP Send    PLAY 1-40
    Should Be Visible    plan-1-40-playing
    Lane Stays    plan-1-40    plan-1-40-head    plan-1-60-head    plan-pad-ghost
    Click    plan-view-timeline
    Lane Stays    tl-1-40    tl-1-40-title    tl-1-60-title    tl-lane-ghost
    Click    plan-view-covers
    Go To    gametype
    ${y}=    Get Property    gt-pad-1-40    y
    Drag    gt-pad-1-40    gt-pad-1-60
    Text Should Contain    toast    Penalty plays: stop it before you move it
    Item Property Should Be    gt-pad-1-40    y    ${y}
    Go To    planning
    OVCP Send    STOP 1-40 MIX 0
    Should Not Be Visible    plan-1-40-playing
    # and once it has stopped it moves
    ${y}=    Get Property    plan-1-40    y
    Drag    plan-1-40-head    plan-1-60-head
    ${there}=    Get Property    plan-1-40    y
    Should Be True    ${there} < ${y}

A Switch Says What It Does Beside It
    [Tags]    DC-61
    ${note}=    Get Property    plan-1-40-note    text
    ${high}=    Get Property    plan-1-40-note    height
    FOR    ${switch}    ${says}    IN
    ...    auto    Each song waits for a press
    ...    shuffle    Shuffle: its songs in any order
    ...    loop    Repeat: after the last song, the first
    ...    hold    Stop goes to the next song
        # pressed twice, the mouse is on it, and it is as it was
        Click    plan-1-40-${switch}
        Item Property Should Be    plan-1-40-${switch}    on    true
        Click    plan-1-40-${switch}
        Item Property Should Be    plan-1-40-${switch}    on    false
        Item Property Should Be    plan-1-40-${switch}    over    true
        Item Property Should Be    plan-1-40-${switch}    says    ${says}
        Text Should Be    plan-1-40-note    ${note}
        Item Property Should Be    plan-1-40-note    height    ${high}
    END
    Sleep    0.5s
    Take Screenshot    switch-tip
    # some room between the heading and the first lane
    ${head}=    Get Property    plan-group-1    y
    ${h}=    Get Property    plan-group-1    height
    ${first}=    Get Property    plan-1-40    y
    Should Be True    ${first} - ${head} - ${h} >= 8

A Lane Removed Elsewhere Leaves The Hand Alone
    [Documentation]    The row that went took the keys with it: Esc then stopped the music, and the lane landed.
    [Tags]    DC-61
    Go To    planning
    OVCP Send    PLAY 1-20 pause/organ-loop
    OVCP Send    LANE ADD 2-5 "Elsewhere"
    Should Be Visible    plan-2-5
    ${y}=    Get Property    plan-1-60    y
    Drag And Hold    plan-1-60-head    plan-1-30-head
    Should Be Visible    plan-pad-ghost
    OVCP Send    LANE REMOVE 2-5
    Should Not Be Visible    plan-2-5
    Press Key    Escape
    Should Not Be Visible    plan-pad-ghost
    Let Go    plan-1-30-head
    Sleep    0.3s
    Item Property Should Be    plan-1-60    y    ${y}
    Should Be Visible    plan-1-20-playing
    OVCP Send    STOP 1-20 MIX 0
