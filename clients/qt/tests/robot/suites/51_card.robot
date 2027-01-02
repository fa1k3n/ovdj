*** Settings ***
Documentation     The card of a wrestling show (#453), against a real ovdj-engine: the match that is now in In-game, the next one, someone
...               else, and the card made in the Set list.
Resource          ../resources/common.resource
Suite Setup       Start A Show
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start A Show
    Start OV DJ Desktop
    Go To    sessions
    Click    gt-file-3-start
    Text Should Be    gametype-preview-name    Professional wrestling
    Click    gametype-confirm
    Text Should Be    gametype-preview-head    Loaded
    Click    gametype-cancel
    OVCP Send    LOADBG 1-20 sfx/make-some-noise LENGTH 1000
    OVCP Send    LOADBG 1-20 goals/rock-the-rink AUTO
    OVCP Send    LOADBG 1-30 pause/organ-loop
    OVCP Send    LOADBG 1-40 pause/warmup-mix
    OVCP Send    LOADBG 1-70 goals/rock-the-rink
    Go To    in-game

There Is No Sting
    [Arguments]    ${lane}
    Click    card-person-${lane}-edit
    Text Should Be    person-sting    None    timeout=0.2s
    [Teardown]    Click    person-cancel

Remove The Wrestler
    Click    person-remove
    Text Should Be    person-remove    Click again: remove    timeout=0.2s
    Click    person-remove

The Window As Before
    Resize Window    1366    768
    Go To Setup    look
    Click    padtext-medium
    Go To    in-game

*** Test Cases ***
The Two Of The Match Are The Large Shortcuts
    [Tags]    DC-166    DC-167
    Text Should Be    ovcp-pad-name-entrance1    Wrestler 1
    Text Should Be    ovcp-pad-name-entrance2    Wrestler 2
    Text Should Be    ovcp-pad-song-1-20    Rock The Rink
    Text Should Be    ovcp-match-now    Match 1 of 3
    Text Should Be    ovcp-nextmatch-title    Wrestler 3 – Wrestler 4
    Text Should Be    ovcp-nextmatch-under    Match 2 of 3
    Take Screenshot    card-ingame

Nothing Lies Over The Words Of Next Match And Someone Else
    [Documentation]    #907: on low shortcuts the icon covered the first letters of NEXT MATCH.
    [Tags]    DC-23    DC-166
    FOR    ${size}    IN    small    medium    large
        Go To Setup    look
        Click    padtext-${size}
        Go To    in-game
        FOR    ${high}    IN    900    768    680    640    600
            Resize Window    1366    ${high}
            Sleep    0.1s
            FOR    ${line}    IN    head    title    under
                ${there}=    Visible Names    ovcp-nextmatch-${line}
                IF    $there    Should Not Overlap    ovcp-nextmatch-sign    ovcp-nextmatch-${line}
            END
            Should Not Overlap    ovcp-someone-sign    ovcp-someone-title
            Should Not Overlap    ovcp-someone-sign    ovcp-someone-under
        END
        Take Screenshot    card-low-${size}
    END
    [Teardown]    Run Keywords    Screenshot If Failed    AND    The Window As Before

One Who Has Come In Is Marked, And Next Match Stops Nothing
    [Tags]    DC-167
    Click    ovcp-pad-entrance2
    Text Should Contain    ovcp-np-title    Organ Loop
    Click    ovcp-nextmatch
    Text Should Be    ovcp-pad-name-entrance1    Wrestler 3
    Text Should Be    ovcp-match-now    Match 2 of 3
    Text Should Contain    ovcp-np-title    Organ Loop
    Take Screenshot    card-next-match
    Click    ovcp-pad-entrance1
    Text Should Contain    ovcp-np-title    Warmup Mix
    Sleep    1s    # sooner it is a double tap (#902)
    Click    ovcp-pad-entrance1
    Text Should Be    ovcp-np-title    Nothing playing
    Text Should Be    ovcp-pad-state-1-40    HAS COME IN

Someone Else Cuts In
    [Tags]    DC-167
    Click    ovcp-someone
    Should Be Visible    someone-1-20
    Text Should Be    someone-1-70-state    MATCH 3
    Take Screenshot    card-someone
    Press Key    Escape
    Should Not Be Visible    someone-1-20
    Click    ovcp-someone
    Click    someone-1-70
    Should Not Be Visible    someone-1-20
    Text Should Contain    ovcp-np-title    Rock The Rink
    OVCP Send    STOP 1-70

The List Of Matches Goes Back And Past
    [Tags]    DC-167
    Click    ovcp-match
    Should Be Visible    match-go-1
    Take Screenshot    card-matches
    Click    match-go-3
    Should Not Be Visible    match-go-1
    Text Should Be    ovcp-match-now    Match 3 of 3
    Text Should Be    ovcp-nextmatch-title    The card is done
    Click    ovcp-match
    Click    match-go-1
    Text Should Be    ovcp-pad-name-entrance1    Wrestler 1

The Third Of A Match Is Held, And The Shortcut It Sits In Is Picked Up
    [Tags]    DC-200
    Go To    planning
    Click    plan-view-card
    Drag    card-person-1-40    card-match-1
    Text Should Be    card-match-1-1-40    Wrestler 3
    Go To    in-game
    Hold Then Drag    ovcp-pad-entrance1/2    ovcp-pad-entrance2
    Should Be Visible    edit-lands
    Press Key    Escape
    Let Go    ingame-edit
    Press Key    Escape
    Should Not Be Visible    edit-ingame
    Go To    planning
    Drag    card-match-1-1-40    card-people
    Should Not Be Visible    card-match-1-1-40

The Card Is Made In The Set List
    [Tags]    DC-168
    Go To    planning
    Click    plan-view-card
    Text Should Be    card-count    The card · 3 matches
    Text Should Be    card-people    Wrestlers · 6
    Text Should Be    card-match-1-state    NOW
    Take Screenshot    card-view
    # a new match with somebody from the list, and one more into it
    Drag    card-person-1-20    card-new
    Text Should Be    card-count    The card · 4 matches
    Text Should Be    card-match-4-1-20    Wrestler 1
    Drag    card-person-1-70    card-match-4    down=0.4
    Text Should Be    card-match-4-1-70    Wrestler 6
    # from one match to another, and out
    Drag    card-match-4-1-70    card-match-2
    Text Should Be    card-match-2-1-70    Wrestler 6
    Should Not Be Visible    card-match-4-1-70
    Drag    card-match-2-1-70    card-people
    Should Not Be Visible    card-match-2-1-70
    # the match that is now stays now where it goes
    Drag    card-match-1-grip    card-match-3-grip
    Text Should Be    card-match-3-state    NOW

The Views Of The Set List Change Without An Error
    [Documentation]    #551: the suite's end looks for errors in the log.
    [Tags]    DC-168
    Click    plan-view-timeline
    Click    plan-view-card
    Click    plan-view-covers
    Click    plan-view-card
    Text Should Be    card-count    The card · 4 matches

What Is Dragged Is In The Menu Too
    [Tags]    DC-168
    Click    card-match-3-more
    Click    card-menu-up
    Text Should Be    card-match-2-state    NOW
    Click    card-match-2-more
    Click    card-menu-rename
    Type Into    card-match-2-field    The first one
    Press Key    Return
    Text Should Be    card-match-2-name    The first one
    Click    card-match-4-more
    Click    card-menu-remove
    Text Should Be    card-count    The card · 4 matches
    Click    card-menu-remove
    Text Should Be    card-count    The card · 3 matches

A Wrestler Has A Name, A Corner, A Sting And A Theme
    [Tags]    DC-169
    Click    card-add-person
    Type Into    person-name    Ada Storm
    Click    person-blue
    Click    person-sting-change
    Type Into    person-song-search    make some
    Click    person-song-song-0
    Click    person-theme-change
    # the stops work beside it (#706)
    OVCP Send    PLAY 1-30
    Should Be Visible    now-bar
    Click    ovcp-stopnow
    Should Not Be Visible    now-bar    timeout=1s
    Type Into    person-song-search    rock the
    Click    person-song-song-0
    Click    person-match-1
    Take Screenshot    card-person
    Click    person-save
    Text Should Be    card-people    Wrestlers · 7
    Text Should Be    card-match-1-1-80    Ada Storm
    OVCP Log Should Contain    LANE ADD 1-80 "Ada Storm" LOOP ON COLOR #6fb3f0 ICON star
    OVCP Log Should Contain    LOADBG 1-80 goals/rock-the-rink AUTO
    # it is read back as it was made
    Click    card-person-1-80-edit
    Text Should Contain    person-sting    Make Some Noise
    Text Should Contain    person-theme    Rock The Rink
    Click    person-sting-off
    Click    person-save
    OVCP Log Should Contain    CLEAR 1-80 PLAN 1 COUNT 2
    # as soon as the lanes are read again
    Wait Until Keyword Succeeds    5s    0.1s    There Is No Sting    1-80
    Click    card-person-1-80-edit
    # not while it plays
    OVCP Send    PLAY 1-80
    Wait Until Keyword Succeeds    5s    0.1s    Should Be Disabled    person-remove
    OVCP Send    STOP 1-80
    Wait Until Keyword Succeeds    5s    0.1s    Remove The Wrestler
    Text Should Be    card-people    Wrestlers · 6

Another Game Type Has No Card
    [Tags]    DC-166
    Go To    sessions
    Click    gt-file-0-start
    Click    gametype-confirm
    Text Should Be    gametype-preview-head    Loaded
    Click    gametype-cancel
    Go To    in-game
    Should Not Be Visible    ovcp-nextmatch
    Should Not Be Visible    ovcp-match
    Go To    planning
    Should Not Be Visible    plan-view-card
