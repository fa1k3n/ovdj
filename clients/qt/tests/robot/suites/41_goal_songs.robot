*** Settings ***
Documentation     A goal song for each player (#402) against a real ovdj-engine: the list in Automation, and the goal shortcut that asks
...               who scored when OVR does not tell.
Resource          ../resources/common.resource
Suite Setup       Start With Songs
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Songs
    Start OV DJ Desktop
    The Box Gets    LOADBG 1-60 goals/rock-the-rink
    The Box Gets    LOADBG 1-20 pause/organ-loop

The Box Gets
    [Arguments]    ${line}
    ${reply}=    Other Client Sends    ${line}
    Should Start With    ${reply}    20

A Player Gets The Song
    [Arguments]    ${number}    ${search}
    Type Into    auto-set-home_players-new    ${number}
    Click    auto-set-home_players-choose
    Text Should Be    player-song-title    Goal song for number ${number}
    Type Into    player-song-search    ${search}
    Click    player-song-song-0

*** Test Cases ***
Players And Their Songs Are Set In Automation
    [Tags]    DC-137    RP-174
    Go To    automation
    Click    script-goal-song-add
    Click    auto-set-home-1-60
    # how long it is asked who scored (#688)
    Item Property Should Be    auto-set-choose    text    5 s
    Click    auto-make
    Text Should Be    auto-1-name    Goal song at a goal
    A Player Gets The Song    17    away horn
    OVCP Log Should Contain    → AUTOMATION SET 1 PARAMS {"home_players":[{"clip":"goals/away-horn","number":17}]}
    Text Should Be    auto-set-home_players-17-song    Away Horn
    A Player Gets The Song    1    organ
    A Player Gets The Song    4    organ
    Text Should Be    auto-set-home_players-4-song    Organ Loop
    Take Screenshot    players-list
    Click    auto-set-home_players-4-remove
    Should Not Be Visible    auto-set-home_players-4-song

The Stops Work While A Song Is Chosen
    [Documentation]    #706: a press on them only closed the list, and the song played on.
    [Tags]    DC-137    DC-164
    Go To    automation
    OVCP Send    PLAY 1-20
    Should Be Visible    now-bar
    Click    auto-set-home_players-17-change
    Should Be Visible    player-song-search
    Should Not Overlap    player-song-card    now-bar
    Take Screenshot    stops-beside-songs
    Click    ovcp-stopnow
    OVCP Log Should Contain    → STOP 1-20 MIX 0    timeout=1s
    Should Not Be Visible    now-bar
    # the choice is not lost
    Should Be Visible    player-song-search    timeout=0.1s
    OVCP Send    PLAY 1-20
    Should Be Visible    now-bar
    # Esc closes the list, and the music plays on
    Press Key    Escape
    Should Not Be Visible    player-song-search
    Should Be Visible    now-bar    timeout=0.1s
    Click    auto-set-home_players-17-change
    Should Be Visible    player-song-search
    Click    ovcp-stop
    Should Not Be Visible    now-bar    timeout=8s
    # it goes with its page
    Click    player-song-cancel
    Should Not Be Visible    player-song-search

The Goal Shortcut Asks Who Scored
    [Tags]    DC-138    RP-173
    Go To    in-game
    Click    ovcp-pad-1-60
    Should Be Visible    who-17
    Text Should Contain    who-title    Home goal: who scored?
    Take Screenshot    who-scored
    # no double-click (#695)
    Sleep    0.7s
    Click    who-17
    Should Not Be Visible    who-scored
    OVCP Log Should Contain    → PLAY 1-60 goals/away-horn ONCE    timeout=3s
    Text Should Be    ovcp-np-title    Away Horn
    Click    ovcp-stop
    Text Should Be    ovcp-np-title    Nothing playing
    # the lane is as it was: the team's song and nothing else
    Go To    planning
    Should Be Visible    plan-1-60-0
    Should Not Be Visible    plan-1-60-1

The Number Can Be Typed
    [Tags]    DC-138
    Go To    in-game
    Press Key    F1
    Should Be Visible    who-scored
    # there is a 1 and a 17: it waits for more
    Press Key    1
    Should Be Visible    who-scored
    Press Key    Return
    OVCP Log Should Contain    → PLAY 1-60 pause/organ-loop ONCE    timeout=3s
    Text Should Be    ovcp-np-title    Organ Loop
    Click    ovcp-stop
    Text Should Be    ovcp-np-title    Nothing playing

A Key Held Down Asks And Does Not Answer
    [Documentation]    #885: the next repeat of F1 was the second press, which plays the team's song; and a 1 became 11.
    [Tags]    DC-24    DC-138
    The Box Gets    AUTOMATION SET 1 PARAMS {"home_players":[{"number":17,"clip":"goals/away-horn"},{"number":11,"clip":"goals/away-horn"},{"number":1,"clip":"pause/organ-loop"}]}
    # the log has the latest 200 messages only: what counts is what comes after this one
    OVCP Send    PING held-from-here
    OVCP Log Should Contain    → PING held-from-here
    Hold Key    F1    repeats=8
    Should Be Visible    who-scored
    Hold Key    1    repeats=4
    Should Be Visible    who-scored    timeout=0.1s
    Press Key    Escape
    Should Not Be Visible    who-scored
    Text Should Be    ovcp-np-title    Nothing playing
    # the repeats may end where they began: it was never played (#963)
    ${log}=    OVCP Log
    Should Contain    ${log}    → PING held-from-here
    Should Not Contain    ${{$log.rsplit("→ PING held-from-here", 1)[1]}}    → PLAY 1-60
    The Box Gets    AUTOMATION SET 1 PARAMS {"home_players":[{"number":17,"clip":"goals/away-horn"},{"number":1,"clip":"pause/organ-loop"}]}

What Is Live Works Under The Question
    [Documentation]    #422: Stop now, Fade out, Announce and the shortcuts are neither covered nor dead while it is asked who scored.
    ...                The stops are in the bar, which is there while something is heard (#419).
    [Tags]    DC-138    DC-164
    OVCP Send    PLAY 1-20
    Should Be Visible    now-bar
    Click    ovcp-pad-1-60
    Should Be Visible    who-scored
    # with a 1 it waits for a 7, and from the beginning again: time enough for what follows on a busy computer
    Press Key    1
    FOR    ${name}    IN    ovcp-announce    ovcp-stop    ovcp-stopnow
        Should Not Overlap    who-card    ${name}
    END
    Take Screenshot    who-scored-beside
    Click    ovcp-announce
    Item Property Should Be    ovcp-announce    on    true
    Click    ovcp-announce
    # it still asks
    Should Be Visible    who-scored    timeout=0.1s
    Click    ovcp-stopnow
    Should Not Be Visible    who-scored    timeout=0.3s
    Sleep    1.5s
    Text Should Be    ovcp-np-title    Nothing playing
    # beside it, on nothing: only closed
    Click    ovcp-pad-1-60
    Should Be Visible    who-scored
    Click    ovcp-nav-in-game
    Should Not Be Visible    who-scored

With Nobody Chosen It Is The Team's
    [Tags]    DC-138
    Go To    automation
    Click    auto-1
    Click    auto-set-choose-less
    Item Property Should Be    auto-set-choose    text    4 s
    Click    auto-set-choose-less
    OVCP Log Should Contain    "choose":3
    Go To    in-game
    Press Key    F1
    Should Be Visible    who-scored
    # a second was too little (#688)
    Sleep    1.5s
    Should Be Visible    who-scored    timeout=0.1s
    Text Should Be    ovcp-np-title    Nothing playing
    Should Not Be Visible    who-scored    timeout=5s
    Text Should Be    ovcp-np-title    Rock The Rink
    Click    ovcp-stop
    Text Should Be    ovcp-np-title    Nothing playing
    # Enter: at once
    The Box Gets    LOADBG 1-60 goals/rock-the-rink
    Go To    planning
    Should Be Visible    plan-1-60-0
    Go To    in-game
    Press Key    F1
    Should Be Visible    who-scored
    Press Key    Return
    Should Not Be Visible    who-scored    timeout=1s
    Text Should Be    ovcp-np-title    Rock The Rink
    Click    ovcp-stop
    Text Should Be    ovcp-np-title    Nothing playing
    # Esc: nothing at all
    Press Key    F1
    Should Be Visible    who-scored
    Press Key    Escape
    Should Not Be Visible    who-scored
    Sleep    3.5s
    Text Should Be    ovcp-np-title    Nothing playing

A Double Click Is The Team's Song
    [Documentation]    #695: the card comes under the finger, and the second press chose the player who happened to be there.
    [Tags]    DC-138
    ${ten}=    Evaluate    ",".join('{"number":%d,"clip":"goals/away-horn"}' % n for n in (1, 4, 7, 9, 12, 17, 21, 24, 55, 88))
    FOR    ${lane}    IN    1-60    1-50
        The Box Gets    AUTOMATION SET 1 PARAMS {"home":"${lane}","choose":5,"home_players":[${ten}]}
        Go To    in-game
        FOR    ${at}    IN    0.1    0.5    0.9
            FOR    ${down}    IN    0.1    0.5    0.9
                The Box Gets    LOADBG ${lane} goals/rock-the-rink
                Wait Until Keyword Succeeds    5s    0.1s    Item Property Should Be    ovcp-pad-${lane}    st    cued
                Click    ovcp-pad-${lane}    at=${at}    down=${down}
                Click    ovcp-pad-${lane}    at=${at}    down=${down}
                Should Not Be Visible    who-scored    timeout=0.5s
                Text Should Be    ovcp-np-title    Rock The Rink
                Click    ovcp-stopnow
                Text Should Be    ovcp-np-title    Nothing playing
            END
        END
    END
