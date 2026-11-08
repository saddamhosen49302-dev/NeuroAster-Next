def main():
    d = 350.0
    r = d / 2.0
    pi = 3.141592653589793
    area = pi * r * r
    result = 0.0
    for _ in range(10_000_000):
        result += area / 1_000_000.0
    print(f"{result:.6f}")

if __name__ == "__main__":
    main()
