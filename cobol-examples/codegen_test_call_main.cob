       IDENTIFICATION DIVISION.
       PROGRAM-ID. CALLMAIN.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-TEXT          PIC X(6) VALUE "BEFORE".
       01  WS-VAL           PIC 9(3) VALUE 10.
       01  WS-KEEP          PIC X(4) VALUE "KEEP".
       01  WS-RET           PIC 9(3) VALUE ZEROS.
       PROCEDURE DIVISION.
       MAIN-PARA.
           PERFORM CALL-IT.
           EXIT PROGRAM.
           DISPLAY "TEXT=" WS-TEXT.
           DISPLAY "VAL=" WS-VAL.
           DISPLAY "KEEP=" WS-KEEP.
           DISPLAY "RET=" WS-RET.
           DISPLAY "RC=" RETURN-CODE.
           STOP RUN.
       CALL-IT.
           CALL "codegen_test_call_sub" USING WS-TEXT, WS-VAL,
                BY CONTENT WS-KEEP RETURNING WS-RET.
