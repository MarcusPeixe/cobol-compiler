       IDENTIFICATION DIVISION.
       PROGRAM-ID. FILLER-TEST.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-RAW PIC X(10) VALUE "2026-12-06".
       01  WS-DATE REDEFINES WS-RAW.
           05 WS-YEAR  PIC X(4).
           05 FILLER   PIC X(1).
           05 WS-MONTH PIC X(2).
           05 FILLER   PIC X(1).
           05 WS-DAY   PIC X(2).
       01  WS-BANNER.
           05 FILLER   PIC X(3) VALUE ">> ".
           05 WS-MSG   PIC X(4) VALUE "DONE".
           05 FILLER   PIC X(3) VALUE " <<".
       PROCEDURE DIVISION.
       MAIN.
           DISPLAY WS-YEAR "/" WS-MONTH "/" WS-DAY.
           DISPLAY WS-BANNER.
           STOP RUN.
