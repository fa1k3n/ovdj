*** Settings ***
Documentation     The Sessions view: teams, saving, loading, deleting (DC-09, requirements/01-se-sessions.md).
Resource          ../resources/common.resource
Suite Setup       Run Keywords    Start RinkDJ    AND    Go To    sessions
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Teams Change On Every Controller
    [Tags]    DC-09    SE-11    SE-12
    Type Into    team-home-name    Norrby U16
    Type Into    team-home-short    u16
    Type Into    team-away-name    <b>Sundby</b>
    Type Into    team-away-short    ${EMPTY}
    Click    btn-teams
    Text Should Be    sb-home-short    U16
    Text Should Be    sb-away-short    BSU
    Engine State Should Be    teams.home.name    Norrby U16
    Engine State Should Be    teams.away.name    <b>Sundby</b>

Text From The Engine Is Shown As Text
    [Tags]    DC-13    SE-16
    Type Into    session-name    <i>U16</i> & co
    Click    btn-saveas
    Text Should Be    session-current    <i>U16</i> & co
    Text Should Be    session-0-name    <i>U16</i> & co
    Click    session-0-delete
    Click    session-0-delete
    Should Not Be Visible    session-0

Save As Names The Session, Save Keeps It
    [Tags]    DC-09    SE-01    SE-03    SE-09
    Type Into    session-name    U16 Home
    Click    btn-saveas
    Text Should Be    session-current    U16 Home
    Text Should Be    footer-session    Session U16 Home
    Text Should Be    session-name    ${EMPTY}
    Text Should Be    session-0-name    U16 Home
    Controller Sends    {"cmd":"play_slot","slot":"pp"}
    Text Should Contain    footer-session    unsaved changes
    Click    btn-save
    Text Should Not Contain    footer-session    unsaved changes
    Take Screenshot    saved

Saving Over Another Session Asks First
    [Tags]    DC-09    SE-13
    Type Into    session-name    Other
    Click    btn-saveas
    Text Should Be    session-current    Other
    Type Into    session-name    U16 Home
    Click    btn-saveas
    Text Should Be    btn-saveas    Replace it
    Text Should Be    session-current    Other
    Click    btn-saveas
    Text Should Be    session-current    U16 Home
    Text Should Be    btn-saveas    Save as

Loading As A New Game Asks Again While Music Plays
    [Tags]    DC-09    SE-05    SE-06
    Controller Sends    {"cmd":"play_slot","slot":"home"}
    Engine State Should Be    score.home    3
    ${i}=    Row Of Session    U16 Home
    Click    session-${i}-fresh
    Text Should Be    session-${i}-fresh    Click again
    Engine State Should Be    score.home    3
    Click    session-${i}-fresh
    Engine State Should Be    score.home    0
    Engine State Should Be    now    None
    Text Should Be    sb-home-short    U16

Continue Loads A Session As It Was Saved
    [Tags]    DC-09    SE-04    SE-17
    ${i}=    Row Of Session    Other
    Click    session-${i}-continue
    Click    session-${i}-continue
    Text Should Be    session-current    Other
    Engine State Should Be    score.home    2
    # what played when it was saved waits, paused, until Play is pressed
    Engine State Should Be    now.id    pp
    Engine State Should Be    now.paused    true

Deleting Asks For A Second Click
    [Tags]    DC-09    SE-07
    ${i}=    Row Of Session    U16 Home
    Click    session-${i}-delete
    Text Should Be    session-${i}-delete    Delete?
    Click    session-${i}-delete
    Text Should Be    session-0-name    Other
    Should Not Be Visible    session-1

*** Keywords ***
Row Of Session
    [Arguments]    ${name}
    FOR    ${i}    IN RANGE    10
        ${n}=    Get Text    session-${i}-name
        IF    $n == $name    RETURN    ${i}
    END
    Fail    No session called ${name}
