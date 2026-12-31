*** Settings ***
Documentation     A game planned at home with the songs of a venue (#178), against a real ovdj-engine with Spotify simulated
...               (--spotify-sim, SP-10): the venue's list read from a stick, a song planned before it can be heard,
...               found on Spotify and confirmed, and the songs the venue lacks marked.
Resource          ../resources/common.resource
Suite Setup       Start At Home
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start At Home
    Start OV DJ Desktop    --spotify-sim
    Go To Setup    spotify
    Click    spotify-login
    ${page}=    Wait Until Keyword Succeeds    3s    0.1s    Client Opened Page
    ${state}=    Evaluate    re.search("state=([^&]+)", $page).group(1)    modules=re
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=${state}
    Click    spotify-paste-done
    Text Should Contain    spotify-status    Spotify: Test User

*** Test Cases ***
A Venue's List Is Read From A Stick
    [Tags]    DC-83
    Should Not Be Visible    footer-venue
    Go To Setup    venues
    Plug In USB Stick    DJ STICK
    Put Song List On Stick    DJ STICK    Brinken
    Text Should Be    venue-read-0    Read Brinken songs    timeout=5s
    Click    venue-read-0
    OVCP Log Should Contain    → VENUE IMPORT
    Text Should Be    venue-at-0    Brinken
    Text Should Contain    venue-at-0-age    made 2 days ago
    Text Should Contain    footer-venue    Planning for Brinken
    # the footer's words lead to its tab (DC-85)
    Go To Setup    look
    Click    footer-venue
    Should Be Visible    setup-venues
    Take Screenshot    venues-setup

A Venue's Song Is Planned Before It Can Be Heard
    [Tags]    DC-83
    Go To    tracks
    Type Into    media-search    arena horn
    Text Should Be    media-song-0    Arena Horn
    Click    media-song-0
    Text Should Contain    venue-song-says    at the venue
    Click    media-lane-1-60
    Press Key    E    item=view-tracks
    OVCP Log Should Contain    → LOADBG 1-60 venue:b2
    OVCP Send    PLAY 1-60
    OVCP Log Should Contain    404 PLAY

The DJ Picks The Spotify Track It Is Heard By
    [Tags]    DC-83
    Click    venue-song-find
    OVCP Log Should Contain    → STREAMING FIND venue:b2
    Text Should Be    venue-song-track-0    Arena Horn
    Text Should Be    venue-song-track-0-off    +0.2 s
    Text Should Be    venue-song-track-2-off    +12.0 s
    Take Screenshot    venue-song-find
    Click    venue-song-track-0-pick
    OVCP Log Should Contain    → STREAMING MATCH venue:b2 spotify:track:
    Text Should Contain    venue-song-says    you picked
    Should Not Be Visible    venue-song-track-0
    Take Screenshot    venue-song-picked
    OVCP Send    PLAY 1-60
    Go To    in-game
    Text Should Contain    ovcp-np-title    Arena Horn
    OVCP Send    STOP 1-60

A Song Spotify Does Not Have Is Still Planned With
    [Tags]    DC-83
    Go To    tracks
    Type Into    media-search    unknown anthem
    Click    media-song-0
    Click    venue-song-find
    Text Should Contain    venue-song-note    nothing like it
    Click    media-lane-1-60
    Press Key    E    item=view-tracks
    OVCP Log Should Contain    → LOADBG 1-60 venue:c3

What The Venue Lacks Is Marked And Can Be Used
    [Tags]    DC-83
    Go To    tracks
    Type Into    media-search    warmup
    Item Property Should Be    edit-from    away    true
    Text Should Contain    edit-facts    not at Brinken
    Click    media-lane-1-20
    Press Key    E    item=view-tracks
    OVCP Log Should Contain    → LOADBG 1-20 pause/warmup-mix
    Type Into    media-search    rock the
    Item Property Should Be    edit-from    away    false
    Type Into    media-search    ${EMPTY}
    Take Screenshot    venue-media
    Go To    planning
    Should Be Visible    plan-spotify
    Take Screenshot    venue-planning

No Venue Is Planned For Any More
    [Tags]    DC-83
    Go To Setup    venues
    Click    venue-at-0-use
    OVCP Log Should Contain    → VENUE USE NONE
    Should Not Be Visible    footer-venue
    Click    venue-at-0-remove
    Click    venue-at-0-remove
    OVCP Log Should Contain    → VENUE REMOVE Brinken
    Should Not Be Visible    venue-at-0
