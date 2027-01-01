*** Settings ***
Documentation     The background is the arena of the game type's sport (#441), and plain without one.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
Another Sport's Game Type Changes The Background
    [Tags]    DC-158    RP-188
    Start From    0    Hockey
    Text Should Be    ingame-background    hockey
    Take Screenshot    background-hockey
    Start From    3    Professional wrestling
    Text Should Be    ingame-background    wrestling
    Take Screenshot    background-wrestling

One's Own Game Type Chooses Its Sport
    [Tags]    DC-158    RP-188
    Go To    sessions
    Click    gt-saveas
    Text Should Be    gt-sport    Professional wrestling
    FOR    ${sport}    IN    bandy    skating    basketball    hall    handball
        Click    gt-sport
        Click    gt-sport-${sport}
        Go To    in-game
        Text Should Be    ingame-background    ${sport}
        Take Screenshot    background-${sport}
        Go To    sessions
        Click    gt-saveas
    END
    Take Screenshot    sport-choice
    Type Into    gt-saveas-name    Our hall
    Click    gt-saveas-ok
    Text Should Be    gt-file-7    Our hall
    Start From    0    Hockey
    Text Should Be    ingame-background    hockey
    Start From    7    Our hall
    Text Should Be    ingame-background    handball
    # the same court in Light (#417)
    Go To Setup    look
    Click    skin-light
    Go To    in-game
    Take Screenshot    background-light
    Go To Setup    look
    Click    skin-dark

Without A Sport It Is Plain
    [Tags]    DC-158    RP-188
    OVCP Send    GAMETYPE SPORT NONE
    Go To    in-game
    Text Should Be    ingame-background    plain
    Take Screenshot    background-plain
    # one that this app does not know
    OVCP Send    GAMETYPE SPORT curling
    Text Should Be    ingame-background    plain

A Party Shows No Score And No Clock
    [Documentation]    Chosen where a preset of one's own is saved (#920), and kept in it.
    [Tags]    DC-196    RP-240
    Start From    0    Hockey
    Should Be Visible    ovcp-score
    Should Be Visible    ovcp-period
    Go To    sessions
    Click    gt-saveas
    Item Property Should Be    gt-show-score    on    true
    Click    gt-show-score
    Item Property Should Be    gt-show-score    on    false
    Take Screenshot    show-switches
    Go To    in-game
    # the clock alone, and its editor
    Should Be Visible    ovcp-period
    Should Not Be Visible    ovcp-score-home
    Click    ovcp-score
    Should Be Visible    ovcp-clock-time
    Should Not Be Visible    ovcp-score-home-plus
    Take Screenshot    show-clock
    Go To    sessions
    Click    gt-saveas
    Click    gt-show-clock
    Item Property Should Be    gt-show-clock    on    false
    Type Into    gt-saveas-name    Our party
    Click    gt-saveas-ok
    Go To    in-game
    Should Not Be Visible    ovcp-score
    Should Not Be Visible    ovcp-score-editor
    Take Screenshot    show-none
    Go To Setup    look
    Click    skin-light
    Go To    in-game
    Take Screenshot    show-none-light
    Go To    sessions
    Click    gt-saveas
    Item Property Should Be    gt-show-score    on    false
    Take Screenshot    show-switches-light
    Go To Setup    look
    Click    skin-dark
    Go To    in-game
    # the score alone
    OVCP Send    GAMETYPE SHOW SCORE ON
    Should Be Visible    ovcp-score-home
    Should Not Be Visible    ovcp-period
    Take Screenshot    show-score
    Start From    0    Hockey
    Should Be Visible    ovcp-period
    Start From    8    Our party
    Should Not Be Visible    ovcp-score

*** Keywords ***
Start From
    [Arguments]    ${place}    ${name}
    Go To    sessions
    Text Should Be    gt-file-${place}    ${name}
    Click    gt-file-${place}-start
    Click    gametype-confirm
    Text Should Be    gametype-preview-head    Loaded
    Click    gametype-cancel
    Go To    in-game
