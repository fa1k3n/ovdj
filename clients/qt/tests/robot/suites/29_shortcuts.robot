*** Settings ***
Documentation     In-game's shortcuts as the operator makes them (#351), against a real ovdj-engine: Edit at the top, sizes, moving, a
...               shortcut with more than one action, and the Set list that says which lanes have one.
Resource          ../resources/common.resource
Suite Setup       Start With Songs
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Songs
    Start OV DJ Desktop
    The Box Gets    LANE ADD 2-20 "Air horn"
    The Box Gets    LOADBG 2-20 sfx/make-some-noise
    The Box Gets    LOADBG 1-60 goals/rock-the-rink
    The Box Gets    LOADBG 1-20 pause/organ-loop
    # what the shipped set of scripts has: a text of one's own, which a shortcut can call for (#414)
    The Box Gets    AUTOMATION ADD alert PARAMS {"text":"Raffle","time":"20:00"}

The Box Gets
    [Arguments]    ${line}
    ${reply}=    Other Client Sends    ${line}
    Should Match Regexp    ${reply}    ^20[12]

*** Test Cases ***
Edit Is Behind A Lock, And Nothing Plays While It Is Open
    [Tags]    DC-150
    Should Be Visible    ovcp-pad-1-60
    Should Not Be Visible    edit-ingame
    Take Screenshot    shortcuts-as-it-comes
    Click    ingame-edit
    Should Be Visible    edit-ingame
    Text Should Be    edit-1-60    Home goal
    Text Should Be    edit-1-60-does    Plays Home goal
    Click    edit-1-60
    # dragged onto another of its size they trade places
    Drag    edit-1-60    edit-1-20
    OVCP Log Should Not Contain    → PLAY
    Take Screenshot    shortcuts-edit

Esc And Cancel Leave Everything As It Was
    [Tags]    DC-150
    Press Key    Escape
    Should Not Be Visible    edit-ingame
    Item Property Should Be    ovcp-pad-1-60    x    0
    Item Property Should Be    ovcp-pad-1-60    y    0

A Shortcut Held Is Picked Up, And What Is Seen Is What It Will Be
    [Tags]    DC-150    DC-200
    ${x}=    Get Property    ovcp-pad-1-40    x
    ${to}=    Get Property    ovcp-pad-1-30    x
    Hold Then Drag    ovcp-pad-1-40    ovcp-pad-1-30
    Should Be Visible    edit-ingame
    # the other one is shown faintly where this one comes from, and an outline where this one lands
    Item Property Should Be    edit-1-30    opacity    0.45
    Item Property Should Be    edit-1-30    x    ${x}
    Should Be Visible    edit-lands
    Take Screenshot    shortcuts-swap-ghost
    Let Go    edit-lands
    Item Property Should Be    edit-1-30    opacity    1
    Item Property Should Be    edit-1-40    x    ${to}
    Item Property Should Be    edit-1-30    x    ${x}
    OVCP Log Should Not Contain    → PLAY
    Press Key    Escape
    Should Not Be Visible    edit-ingame

Let Go Outside It Stays Where It Was
    [Tags]    DC-200
    ${x}=    Get Property    ovcp-pad-1-60    x
    Hold Then Drag    ovcp-pad-1-60    ingame-edit
    Should Be Visible    edit-ingame
    Should Not Be Visible    edit-lands
    Let Go    ingame-edit
    Item Property Should Be    edit-1-60    x    ${x}
    Press Key    Escape

A Short Press Plays, And A Long One Too While A Song Is Heard
    [Tags]    DC-24    DC-200
    Click    ovcp-pad-1-60
    Text Should Contain    now-bar-title    Rock The Rink
    Should Not Be Visible    edit-ingame
    Sleep    1.2s
    Press And Hold    ovcp-pad-1-60    0.8s
    Should Not Be Visible    edit-ingame
    Should Not Be Visible    now-bar    timeout=10s
    # as it was, for the tests after this one; a press within a second of the one that stopped it would do nothing (#965)
    Sleep    1.2s
    The Box Gets    LOADBG 1-60 goals/rock-the-rink

While A Song Fades Out A Long Press Plays
    [Tags]    DC-200
    The Box Gets    PLAY 1-60
    Should Be Visible    now-bar
    The Box Gets    STOP 1-60 MIX 6000
    Text Should Be    now-bar-state    FADES OUT    timeout=2s
    OVCP Log Should Not Contain    → PLAY 1-20
    Press And Hold    ovcp-pad-1-20    0.8s
    OVCP Log Should Contain    → PLAY 1-20
    Should Not Be Visible    edit-ingame
    The Box Gets    STOP 1-20 MIX 0
    Should Not Be Visible    now-bar    timeout=10s
    The Box Gets    LOADBG 1-60 goals/rock-the-rink
    The Box Gets    LOADBG 1-20 pause/organ-loop

While A Game Is On It Is A Press
    [Tags]    DC-200
    The Box Gets    MATCH SET PERIOD 1 CLOCK 01:00 RUN ON
    Sleep    0.5s
    Press And Hold    ovcp-pad-1-40    0.8s
    Should Not Be Visible    edit-ingame
    The Box Gets    MATCH SET PERIOD 0 CLOCK 00:00 RUN OFF
    Sleep    0.5s

Slid Off It Is Taken Back
    [Tags]    DC-200
    Drag And Hold    ovcp-pad-1-40    ingame-edit
    Sleep    0.8s
    Should Not Be Visible    edit-ingame
    Let Go    ingame-edit
    Should Not Be Visible    edit-ingame

Held To Announce It Speaks, And Is Not Picked Up
    [Tags]    DC-200
    Click    ingame-edit
    Double Click    edit-announce
    Wait Until Still    shortcut-action-0-choice
    Click    shortcut-action-0-choice
    Wait Until Still    shortcut-pick-hold
    Click    shortcut-pick-hold
    Click    shortcut-save
    Click    edit-done
    OVCP Log Should Not Contain    DUCK
    Press And Hold    ovcp-announce    0.8s
    OVCP Log Should Contain    DUCK
    Should Not Be Visible    edit-ingame

In The Light Look
    [Tags]    DC-200
    Go To Setup    look
    Click    skin-light
    Go To    in-game
    Hold Then Drag    ovcp-pad-1-40    ovcp-pad-1-30
    Item Property Should Be    edit-1-30    opacity    0.45
    Take Screenshot    shortcuts-swap-light
    Press Key    Escape
    Item Property Should Be    edit-1-30    opacity    1
    Let Go    ingame-edit
    Press Key    Escape
    Should Not Be Visible    edit-ingame
    Go To Setup    look
    Click    skin-dark
    Go To    in-game

A Shortcut Gets Another Size And Place
    [Tags]    DC-150
    ${wide}=    Get Property    ovcp-pad-1-60    width
    Click    ingame-edit
    Click    edit-1-60-S
    Click    edit-done
    Should Not Be Visible    edit-ingame
    ${now}=    Get Property    ovcp-pad-1-60    width
    Should Be True    ${now} < ${wide} / 1.8
    # it plays as before, and another press stops it
    Click    ovcp-pad-1-60
    OVCP Log Should Contain    → PLAY 1-60
    Item Property Should Be    ovcp-pad-1-60    st    playing
    Click    ovcp-stopnow

One Press Does Two Things At Once
    [Tags]    DC-151    RP-185
    Click    ingame-edit
    Click    edit-add
    Text Should Be    shortcut-title    New shortcut
    # the page scrolls to its list one frame after the list opens
    Wait Until Still    shortcut-add-play
    Click    shortcut-add-play
    Should Be Visible    shortcut-pick-1-20
    Wait Until Still    shortcut-pick-1-20
    Click    shortcut-pick-1-20
    Wait Until Still    shortcut-add
    Click    shortcut-add
    Wait Until Still    shortcut-add-run
    Click    shortcut-add-run
    Text Should Be    shortcut-action-0    Play a lane
    Text Should Be    shortcut-action-1    Run an automation
    Type Into    shortcut-name    Break and raffle
    Text Should Be    shortcut-preview    Break and raffle
    Click    shortcut-icon-star
    Take Screenshot    shortcuts-editor
    Click    shortcut-save
    Should Not Be Visible    shortcut-dialog
    Click    edit-done
    Text Should Be    ovcp-pad-name-s1    Break and raffle
    Item Property Should Be    ovcp-pad-more-s1    count    1
    Take Screenshot    shortcuts-own
    Click    ovcp-pad-s1
    OVCP Log Should Contain    → PLAY 1-20
    OVCP Log Should Contain    → AUTOMATION RUN 1
    # the next press stops the music, and runs nothing
    Item Property Should Be    ovcp-pad-s1    st    playing
    Sleep    1s    # sooner it is a double tap (#902)
    Click    ovcp-pad-s1
    OVCP Log Should Contain    → STOP 1-20
    ${log}=    OVCP Log
    Should Contain X Times    ${log}    → AUTOMATION RUN 1    1

The Right Click Has The Rest
    [Tags]    DC-150
    Click    ingame-edit
    Right Click    edit-1-50
    Take Screenshot    shortcuts-menu
    Click    edit-menu-remove
    Text Should Be    edit-ask    Remove Away goal from In-game?
    Text Should Contain    edit-ask-note    its songs stay
    Take Screenshot    shortcuts-remove
    Click    edit-ask-yes
    Should Not Be Visible    edit-1-50
    Click    edit-done
    Should Not Be Visible    ovcp-pad-1-50

The Set List Says Which Lanes Have One
    [Tags]    DC-151
    Go To    planning
    Text Should Be    plan-1-60-ingame    In-game
    Text Should Be    plan-1-50-ingame    Not in In-game
    Take Screenshot    shortcuts-setlist
    Click    plan-1-50-ingame
    Text Should Be    plan-1-50-ingame    In-game
    Go To    in-game
    Should Be Visible    ovcp-pad-1-50

Music That Starts Locks It Again
    [Tags]    DC-150
    Click    ingame-edit
    Click    edit-1-40-M
    The Box Gets    PLAY 1-20
    Should Not Be Visible    edit-ingame
    Text Should Contain    toast    locked again
    Item Property Should Be    ovcp-pad-1-20    st    playing
    The Box Gets    STOP 1-20 MIX 0

All Are There With Little Height, And As It Came Is One Press
    [Tags]    DC-150
    Resize Window    1366    560
    Take Screenshot    shortcuts-low
    FOR    ${b}    IN    ovcp-cut    ovcp-crossfade    ovcp-beat    ovcp-pad-1-50
        ${h}=    Get Property    ${b}    height
        Should Be True    ${h} >= 32
    END
    Resize Window    1366    768
    Click    ingame-edit
    Click    edit-asitcame
    Click    edit-done
    Should Not Be Visible    ovcp-pad-s1
    Item Property Should Be    ovcp-pad-1-60    x    0
    Should Be Visible    ovcp-beat
