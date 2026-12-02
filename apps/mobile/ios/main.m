// iOS entry point: hands control to the Rust runtime (winit runs
// UIApplicationMain inside `main_rs`).
extern void main_rs(void);

int main(int argc, char *argv[]) {
    (void)argc;
    (void)argv;
    main_rs();
    return 0;
}
