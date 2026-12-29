*** Settings ***
Documentation     The site that the game is on (#467): handball on Profixio and basketball on Genius Sports, chosen in Setup, and their events in
...               the Game sheet. Against the web screen's fake engine, whose games and players are invented.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop On The Fake
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
With Nothing Fed The Choice Stays On The Desk
    [Tags]    DC-182
    Go To Setup    game
    Click    feed-gametime-off
    Click    feed-matchdata-off
    Should Not Be Visible    feed-matchdata-state
    Click    site-profixio
    Text Should Be    feed-gametime-profixio    Profixio
    Text Should Be    ovr-game-text    No game chosen
    Click    btn-ovr-change
    Text Should Be    ovr-games-note    First take the game time or the match data from Profixio.
    Take Screenshot    site-chosen

A Handball Game On Profixio
    [Tags]    DC-182
    Click    feed-gametime-profixio
    Click    ovr-game-0
    Click    feed-matchdata-profixio
    Text Should Be    feed-matchdata-state    From Profixio
    Text Should Contain    ovr-game-text    IK Testhof – Provstads HK
    Take Screenshot    site-profixio
    Go To    in-game
    Text Should Be    ovcp-score-source    Profixio
    Text Should Be    ovcp-row-p2    16:27 PENALTY PRO #8 Greta Skissgren 2 min, Utvisning
    Text Should Contain    ovcp-row-p3    GOAL TES #7 Mira Testlund
    Take Screenshot    sheet-handball

Another Site Takes Both Along
    [Tags]    DC-182
    Go To Setup    game
    Click    site-genius
    Click    ovr-game-0
    Text Should Be    feed-gametime-state    From Genius Sports
    Text Should Be    feed-matchdata-state    From Genius Sports
    Text Should Contain    feed-gametime-note    Genius Sports can be 40 seconds late
    Take Screenshot    site-genius
    Go To    in-game
    Text Should Be    ovcp-row-g2    05:31 FOUL PRO #23 Ines Mallare personal
    Text Should Contain    ovcp-row-g4    BASKET PRO #14 Tuva Attrappsson
    Take Screenshot    sheet-basketball

*** Keywords ***
Start OV DJ Desktop On The Fake
    Start Fake OVCP
    Start Client
    Text Should Be    ovcp-conn    Connected
