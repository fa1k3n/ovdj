*** Settings ***
Documentation     Spotify where the browser lacks Widevine, such as on a Raspberry Pi (#511): it is asked for first, and what goes wrong is said.
...               Google's service is one that does not answer (OVDJ_WIDEVINE_SERVICE).
Resource          ../resources/common.resource
Library           OperatingSystem
Suite Setup       Start Without Widevine
Suite Teardown    Run Keywords    Stop OV DJ Desktop    AND    Remove Environment Variable    OVDJ_WIDEVINE_SERVICE
Test Teardown     Screenshot If Failed

*** Test Cases ***
Widevine Is Asked For Before The Login
    [Tags]    SP-18    SP-14
    Go To Setup    spotify
    Text Should Contain    spotify-status    Widevine
    Text Should Be    status-spotify    No Spotify
    Text Should Be    spotify-rules    Spotify is for private listening. Use your own files at games.
    Should Be Visible    spotify-fetch
    Should Not Be Visible    spotify-login
    Take Screenshot    spotify-module

It Says When It Cannot Be Fetched And Can Be Asked Again
    [Tags]    SP-16    SP-18
    Click    spotify-fetch
    OVCP Log Should Contain    → STREAMING SPOTIFY FETCH
    Text Should Contain    spotify-status    could not be fetched from Google
    Should Be Visible    spotify-fetch
    Take Screenshot    spotify-module-away

*** Keywords ***
Start Without Widevine
    Set Environment Variable    OVDJ_WIDEVINE_SERVICE    http://127.0.0.1:9/
    Start OV DJ Desktop    --spotify-client-id    none
