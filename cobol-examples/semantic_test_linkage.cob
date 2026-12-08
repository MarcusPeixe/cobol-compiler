       IDENTIFICATION DIVISION.
       PROGRAM-ID. SEMLINK.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-CODE          PIC 9(4) VALUE ZEROS.
       LINKAGE SECTION.
       01  LNK-REC.
           05  LNK-NUM      PIC 9(3).
           05  LNK-STR      PIC X(5).
       PROCEDURE DIVISION USING LNK-REC.
           ADD 1 TO LNK-NUM.
           MOVE "OK" TO LNK-STR.
           MOVE 7 TO RETURN-CODE.
           MOVE RETURN-CODE TO WS-CODE.
           IF RETURN-CODE = 7
               DISPLAY WS-CODE
           END-IF.
           GOBACK.
