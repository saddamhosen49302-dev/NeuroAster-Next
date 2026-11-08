int main(void) {
    double x = 1.0;
    long long i = 0;
    while (i < 5000000) {
        x *= 1.0000001;
        if (x > 100.0) x = 1.0;
        i++;
    }
    return 0;
}
