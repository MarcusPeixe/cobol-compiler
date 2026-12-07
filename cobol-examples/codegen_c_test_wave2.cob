       IDENTIFICATION DIVISION.
       PROGRAM-ID. WAVE2-C.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-BASE       PIC X(4) VALUE "1234".
       01  WS-REDEF      REDEFINES WS-BASE PIC 9(4).
       01  WS-REDEF-G    REDEFINES WS-BASE.
           05 WS-R1      PIC X(2).
           05 WS-R2      PIC 9(2).
       01  WS-GRP        VALUE "XY12".
           05 WS-G-A     PIC X(2).
           05 WS-G-B     PIC 9(2).
       01  WS-DASH       PIC X(5) VALUE ALL "-".
       01  WS-AB         PIC X(5) VALUE ALL "AB".
       01  WS-FLAG       PIC X(1) VALUE "N".
           88 FL-YES     VALUE "Y".
       01  WS-ARR-GRP.
           05 WS-ARR     PIC X(3) OCCURS 3 TIMES.
              88 ARR-HIT VALUE "OK ".
       01  WS-SDEC       PIC S9(3) VALUE -25.
       01  WS-IDX-R      PIC 9(1) VALUE 2.
       01  WS-ALPHA      PIC X(4) VALUE "Ab c".
       01  WS-UPPER      PIC X(4) VALUE "ABCD".
       01  WS-LOWER      PIC X(4) VALUE "abcd".
       01  WS-STR        PIC X(6) VALUE "ABCDEF".
       01  WS-REC.
           05 REC-TXT    PIC X(4) VALUE "ABCD".
           05 REC-NUM    PIC 9(3) VALUE 123.
           05 FILLER     PIC X(1) VALUE "!".
       01  WS-C1.
           05 F1         PIC 9(2) VALUE 12.
           05 FILLER     PIC X(1) VALUE "A".
           05 SUB.
              10 S1      PIC X(3) VALUE "YES".
       01  WS-C2.
           05 FILLER     PIC X(1) VALUE "Z".
           05 F1         PIC 9(2) VALUE ZEROS.
           05 SUB.
              10 S1      PIC X(3) VALUE "NO ".
       01  WS-BLANK      PIC X(3) VALUE SPACES.
       01  WS-HI         PIC X(2) VALUE HIGH-VALUES.
       01  WS-LO         PIC X(2) VALUE LOW-VALUES.
       01  WS-ZERO-TXT   PIC X(3) VALUE ZEROS.
       01  WS-ED-CM      PIC ZZ,ZZ9.99.
       01  WS-ED-STAR    PIC **,**9.99.
       01  WS-ED-B       PIC 99B99.
       01  WS-ED-00      PIC 9900.
       01  WS-ED-SL      PIC 99/99/9999.
       01  WS-ED-FXD     PIC $ZZ,ZZ9.99.
       01  WS-ED-FLT     PIC $$$9.99.
       01  WS-ED-FLC     PIC $$,$$9.99.
       01  WS-ED-PLS     PIC +++9.
       01  WS-ED-MNS     PIC ---9.
       PROCEDURE DIVISION.
       MAIN-PARA.
           ADD 6 TO WS-REDEF.
           DISPLAY "REDEF=" WS-BASE "|" WS-R1 "|" WS-R2.
           DISPLAY "GRP=" WS-GRP "|" WS-G-A "|" WS-G-B.
           DISPLAY "ALL=" WS-DASH "|" WS-AB.

           SET FL-YES ARR-HIT(2) TO TRUE.
           IF FL-YES AND ARR-HIT(2)
               DISPLAY "SET88=" WS-FLAG "|" WS-ARR(2)
           END-IF.

           IF WS-SDEC IS NUMERIC AND WS-ALPHA IS ALPHABETIC
               DISPLAY "CLS1=OK"
           END-IF.
           IF WS-UPPER IS ALPHABETIC-UPPER
               AND WS-LOWER IS ALPHABETIC-LOWER
               AND WS-ALPHA IS NOT NUMERIC
               DISPLAY "CLS2=OK"
           END-IF.
           EVALUATE WS-ALPHA
               WHEN IS NOT NUMERIC
                   DISPLAY "EVCLS=OK"
               WHEN OTHER
                   DISPLAY "EVCLS=BAD"
           END-EVALUATE.

           DISPLAY "RM1=" WS-STR(2:2) "|" WS-STR(4:).
           MOVE "Q" TO WS-STR(WS-IDX-R:2).
           DISPLAY "RM2=" WS-STR.

           INITIALIZE WS-REC
               REPLACING ALPHANUMERIC BY "*"
                         NUMERIC BY 9.
           DISPLAY "INIT=" REC-TXT "|" REC-NUM "|" WS-REC.

           MOVE CORRESPONDING WS-C1 TO WS-C2.
           DISPLAY "CORR=" WS-C2.

           IF WS-BLANK = SPACES AND WS-HI = HIGH-VALUES
               AND WS-LO = LOW-VALUES AND WS-ZERO-TXT = ZEROS
               DISPLAY "FIG=OK"
           END-IF.
           EVALUATE WS-BLANK
               WHEN SPACES
                   DISPLAY "EVFIG=OK"
               WHEN OTHER
                   DISPLAY "EVFIG=BAD"
           END-EVALUATE.

           MOVE 1234.56 TO WS-ED-CM WS-ED-STAR WS-ED-FXD WS-ED-FLC.
           DISPLAY "CM=[" WS-ED-CM "] ST=[" WS-ED-STAR "]".
           DISPLAY "FX=[" WS-ED-FXD "] FC=[" WS-ED-FLC "]".
           MOVE 1234 TO WS-ED-B.
           MOVE 45 TO WS-ED-00.
           MOVE 07122026 TO WS-ED-SL.
           DISPLAY "B=[" WS-ED-B "] Z=[" WS-ED-00 "] D=[" WS-ED-SL "]".
           MOVE 5.25 TO WS-ED-FLT.
           DISPLAY "FLT1=[" WS-ED-FLT "]".
           MOVE 123.45 TO WS-ED-FLT.
           DISPLAY "FLT2=[" WS-ED-FLT "]".
           MOVE 5 TO WS-ED-PLS.
           MOVE -5 TO WS-ED-MNS.
           DISPLAY "SGN1=[" WS-ED-PLS "] [" WS-ED-MNS "]".
           MOVE -5 TO WS-ED-PLS.
           MOVE 5 TO WS-ED-MNS.
           DISPLAY "SGN2=[" WS-ED-PLS "] [" WS-ED-MNS "]".
           STOP RUN.
