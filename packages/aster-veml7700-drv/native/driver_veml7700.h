/**
 * Copyright (c) 2015 - present LibDriver All rights reserved
 * 
 * The MIT License (MIT)
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in all
 * copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
 * SOFTWARE. 
 *
 * @file      driver_veml7700.h
 * @brief     driver veml7700 header file
 * @version   1.0.0
 * @author    Shifeng Li
 * @date      2025-11-30
 *
 * <h3>history</h3>
 * <table>
 * <tr><th>Date        <th>Version  <th>Author      <th>Description
 * <tr><td>2025/11/30  <td>1.0      <td>Shifeng Li  <td>first upload
 * </table>
 */

#ifndef DRIVER_VEML7700_H
#define DRIVER_VEML7700_H

#include <stdio.h>
#include <stdint.h>
#include <string.h>

#ifdef __cplusplus
extern "C"{
#endif

/**
 * @defgroup veml7700_driver veml7700 driver function
 * @brief    veml7700 driver modules
 * @{
 */

/**
 * @addtogroup veml7700_basic_driver
 * @{
 */

/**
 * @brief veml7700 auto range high threshold definition
 */
#ifndef VEML7700_AUTO_RANGE_HIGH_THRESHOLD
    #define VEML7700_AUTO_RANGE_HIGH_THRESHOLD        0xFF00U        /**< 0xFF00 */
#endif

/**
 * @brief veml7700 auto range low threshold definition
 */
#ifndef VEML7700_AUTO_RANGE_LOW_THRESHOLD
    #define VEML7700_AUTO_RANGE_LOW_THRESHOLD        0x00FFU        /**< 0x00FF */
#endif

/**
 * @brief veml7700 bool enumeration definition
 */
typedef enum
{
    VEML7700_BOOL_DISABLE = 0x0,        /**< disable */
    VEML7700_BOOL_ENABLE  = 0x1,        /**< enable */
} veml7700_bool_t;

/**
 * @brief veml7700 als gain enumeration definition
 */
typedef enum
{
    VEML7700_ALS_GAIN_1       = 0x0,        /**< gain 1 */
    VEML7700_ALS_GAIN_2       = 0x1,        /**< gain 2 */
    VEML7700_ALS_GAIN_1_DIV_8 = 0x2,        /**< gain 1/8 */
    VEML7700_ALS_GAIN_1_DIV_4 = 0x3,        /**< gain 1/4 */
} veml7700_als_gain_t;

/**
 * @brief veml7700 als integration time enumeration definition
 */
typedef enum
{
    VEML7700_ALS_INTEGRATION_TIME_25MS  = 0xC,        /**< 25ms */
    VEML7700_ALS_INTEGRATION_TIME_50MS  = 0x8,        /**< 50ms */
    VEML7700_ALS_INTEGRATION_TIME_100MS = 0x0,        /**< 100ms */
    VEML7700_ALS_INTEGRATION_TIME_200MS = 0x1,        /**< 200ms */
    VEML7700_ALS_INTEGRATION_TIME_400MS = 0x2,        /**< 400ms */
    VEML7700_ALS_INTEGRATION_TIME_800MS = 0x3,        /**< 800ms */
} veml7700_als_integration_time_t;

/**
 * @brief veml7700 als persistence enumeration definition
 */
typedef enum
{
    VEML7700_ALS_PERSISTENCE_1 = 0x0,        /**< persistence protect number 1 */
    VEML7700_ALS_PERSISTENCE_2 = 0x1,        /**< persistence protect number 2 */
    VEML7700_ALS_PERSISTENCE_4 = 0x2,        /**< persistence protect number 4 */
    VEML7700_ALS_PERSISTENCE_8 = 0x3,        /**< persistence protect number 8 */
} veml7700_als_persistence_t;

/**
 * @brief veml7700 als mode enumeration definition
 */
typedef enum
{
    VEML7700_ALS_MODE_POWER_ON  = 0x0,        /**< als power on */
    VEML7700_ALS_MODE_SHUT_DOWN = 0x1,        /**< als shut down */
} veml7700_als_mode_t;

/**
 * @brief veml7700 power saving mode enumeration definition
 *
 *    als_integration_time                    refresh time                  
 *                             mode1        mode2        mode3        mode4
 *          100ms              600ms        1100ms       2100ms       4100ms
 *          200ms              700ms        1200ms       2200ms       4200ms
 *          400ms              900ms        1400ms       2400ms       4400ms
 *          800ms              1300ms       1800ms       2800ms       4800ms
 */
typedef enum
{
    VEML7700_POWER_SAVING_MODE1 = 0x0,        /**< mode 1 */
    VEML7700_POWER_SAVING_MODE2 = 0x1,        /**< mode 2 */
    VEML7700_POWER_SAVING_MODE3 = 0x2,        /**< mode 3 */
    VEML7700_POWER_SAVING_MODE4 = 0x3,        /**< mode 4 */
} veml7700_power_saving_mode_t;

/**
 * @brief veml7700 handle structure definition
 */
typedef struct veml7700_handle_s
{
    uint8_t (*iic_init)(void);                                                          /**< point to an iic_init function address */
    uint8_t (*iic_deinit)(void);                                                        /**< point to an iic_deinit function address */
    uint8_t (*iic_read)(uint8_t addr, uint8_t reg, uint8_t *buf, uint16_t len);         /**< point to an iic_read function address */
    uint8_t (*iic_write)(uint8_t addr, uint8_t reg, uint8_t *buf, uint16_t len);        /**< point to an iic_write function address */
    void (*delay_ms)(uint32_t ms);                                                      /**< point to a delay_ms function address */
    void (*debug_print)(const char *const fmt, ...);                                    /**< point to a debug_print function address */
    uint8_t inited;                                                                     /**< inited flag */
    uint8_t auto_mode;                                                                  /**< auto mode flag */
} veml7700_handle_t;

/**
 * @brief veml7700 information structure definition
 */
typedef struct veml7700_info_s
{
    char chip_name[32];                /**< chip name */
    char manufacturer_name[32];        /**< manufacturer name */
    char interface[8];                 /**< chip interface name */
    float supply_voltage_min_v;        /**< chip min supply voltage */
    float supply_voltage_max_v;        /**< chip max supply voltage */
    float max_current_ma;              /**< chip max current */
    float temperature_min;             /**< chip min operating temperature */
    float temperature_max;             /**< chip max operating temperature */
    uint32_t driver_version;           /**< driver version */
} veml7700_info_t;

/**
 * @}
 */

/**
 * @defgroup veml7700_link_driver veml7700 link driver function
 * @brief    veml7700 link driver modules
 * @ingroup  veml7700_driver
 * @{
 */

/**
 * @brief     initialize veml7700_handle_t structure
 * @param[in] HANDLE pointer to a veml7700 handle structure
 * @param[in] STRUCTURE veml7700_handle_t
 * @note      none
 */
#define DRIVER_VEML7700_LINK_INIT(HANDLE, STRUCTURE)               memset(HANDLE, 0, sizeof(STRUCTURE))

/**
 * @brief     link iic_init function
 * @param[in] HANDLE pointer to a veml7700 handle structure
 * @param[in] FUC pointer to an iic_init function address
 * @note      none
 */
#define DRIVER_VEML7700_LINK_IIC_INIT(HANDLE, FUC)                 (HANDLE)->iic_init = FUC

/**
 * @brief     link iic_deinit function
 * @param[in] HANDLE pointer to a veml7700 handle structure
 * @param[in] FUC pointer to a iic_deinit function address
 * @note      none
 */
#define DRIVER_VEML7700_LINK_IIC_DEINIT(HANDLE, FUC)               (HANDLE)->iic_deinit = FUC

/**
 * @brief     link iic_read function
 * @param[in] HANDLE pointer to a veml7700 handle structure
 * @param[in] FUC pointer to an iic_read function address
 * @note      none
 */
#define DRIVER_VEML7700_LINK_IIC_READ(HANDLE, FUC)                 (HANDLE)->iic_read = FUC

/**
 * @brief     link iic_write function
 * @param[in] HANDLE pointer to a veml7700 handle structure
 * @param[in] FUC pointer to an iic_write function address
 * @note      none
 */
#define DRIVER_VEML7700_LINK_IIC_WRITE(HANDLE, FUC)                (HANDLE)->iic_write = FUC

/**
 * @brief     link delay_ms function
 * @param[in] HANDLE pointer to a veml7700 handle structure
 * @param[in] FUC pointer to a delay_ms function address
 * @note      none
 */
#define DRIVER_VEML7700_LINK_DELAY_MS(HANDLE, FUC)                 (HANDLE)->delay_ms = FUC

/**
 * @brief     link debug_print function
 * @param[in] HANDLE pointer to a veml7700 handle structure
 * @param[in] FUC pointer to a debug_print function address
 * @note      none
 */
#define DRIVER_VEML7700_LINK_DEBUG_PRINT(HANDLE, FUC)              (HANDLE)->debug_print = FUC

/**
 * @}
 */

/**
 * @defgroup veml7700_basic_driver veml7700 basic driver function
 * @brief    veml7700 basic driver modules
 * @ingroup  veml7700_driver
 * @{
 */

/**
 * @brief      get chip's information
 * @param[out] *info pointer to a veml7700 info structure
 * @return     status code
 *             - 0 success
 *             - 2 handle is NULL
 * @note       none
 */
uint8_t veml7700_info(veml7700_info_t *info);

/**
 * @brief     initialize the chip
 * @param[in] *handle pointer to a veml7700 handle structure
 * @return    status code
 *            - 0 success
 *            - 1 iic failed
 *            - 2 handle is NULL
 *            - 3 linked functions is NULL
 *            - 4 id is invalid
 * @note      none
 */
uint8_t veml7700_init(veml7700_handle_t *handle);

/**
 * @brief     close the chip
 * @param[in] *handle pointer to a veml7700 handle structure
 * @return    status code
 *            - 0 success
 *            - 1 iic deinit failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 *            - 4 power down failed
 * @note      none
 */
uint8_t veml7700_deinit(veml7700_handle_t *handle);

/**
 * @brief      read als channel
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *raw pointer to a raw lux buffer
 * @param[out] *lux pointer to a converted lux buffer
 * @return     status code
 *             - 0 success
 *             - 1 read als failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 *             - 4 calculate failed
 *             - 5 run auto range failed
 * @note       none
 */
uint8_t veml7700_read_als(veml7700_handle_t *handle, uint16_t *raw, double *lux);

/**
 * @brief      read white channel
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *raw pointer to a raw lux buffer
 * @return     status code
 *             - 0 success
 *             - 1 read white failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_read_white(veml7700_handle_t *handle, uint16_t *raw);

/**
 * @brief     set auto range
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] enable bool value
 * @return    status code
 *            - 0 success
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_auto_range(veml7700_handle_t *handle, veml7700_bool_t enable);

/**
 * @brief      get auto range
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *enable pointer to a bool value buffer
 * @return     status code
 *             - 0 success
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_auto_range(veml7700_handle_t *handle, veml7700_bool_t *enable);

/**
 * @brief     set als gain
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] gain als gain
 * @return    status code
 *            - 0 success
 *            - 1 set als gain failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_als_gain(veml7700_handle_t *handle, veml7700_als_gain_t gain);

/**
 * @brief      get als gain
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *gain pointer to an als gain buffer
 * @return     status code
 *             - 0 success
 *             - 1 get als gain failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_als_gain(veml7700_handle_t *handle, veml7700_als_gain_t *gain);

/**
 * @brief     set als integration time
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] t als integration time
 * @return    status code
 *            - 0 success
 *            - 1 set als integration time failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_als_integration_time(veml7700_handle_t *handle, veml7700_als_integration_time_t t);

/**
 * @brief      get als integration time
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *t pointer to an als integration time buffer
 * @return     status code
 *             - 0 success
 *             - 1 get als integration time failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_als_integration_time(veml7700_handle_t *handle, veml7700_als_integration_time_t *t);

/**
 * @brief     set als persistence
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] persistence als persistence
 * @return    status code
 *            - 0 success
 *            - 1 set als persistence failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_als_persistence(veml7700_handle_t *handle, veml7700_als_persistence_t persistence);

/**
 * @brief      get als persistence
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *persistence pointer to an als persistence buffer
 * @return     status code
 *             - 0 success
 *             - 1 get als persistence failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_als_persistence(veml7700_handle_t *handle, veml7700_als_persistence_t *persistence);

/**
 * @brief     enable or disable als interrupt
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] enable bool value
 * @return    status code
 *            - 0 success
 *            - 1 set als interrupt failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_als_interrupt(veml7700_handle_t *handle, veml7700_bool_t enable);

/**
 * @brief      get als interrupt status
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *enable pointer to a bool value buffer
 * @return     status code
 *             - 0 success
 *             - 1 get als interrupt failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_als_interrupt(veml7700_handle_t *handle, veml7700_bool_t *enable);

/**
 * @brief     set als mode
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] mode als mode
 * @return    status code
 *            - 0 success
 *            - 1 set als mode failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_als_mode(veml7700_handle_t *handle, veml7700_als_mode_t mode);

/**
 * @brief      get als mode
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *mode pointer to an als mode buffer
 * @return     status code
 *             - 0 success
 *             - 1 get als mode failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_als_mode(veml7700_handle_t *handle, veml7700_als_mode_t *mode);

/**
 * @brief     set als high threshold
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] threshold high threshold
 * @return    status code
 *            - 0 success
 *            - 1 set als high threshold failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_als_high_threshold(veml7700_handle_t *handle, uint16_t threshold);

/**
 * @brief      get als high threshold
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *threshold pointer to a high threshold buffer
 * @return     status code
 *             - 0 success
 *             - 1 get als high threshold failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_als_high_threshold(veml7700_handle_t *handle, uint16_t *threshold);

/**
 * @brief     set als low threshold
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] threshold low threshold
 * @return    status code
 *            - 0 success
 *            - 1 set als low threshold failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_als_low_threshold(veml7700_handle_t *handle, uint16_t threshold);

/**
 * @brief      get als low threshold
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *threshold pointer to a low threshold buffer
 * @return     status code
 *             - 0 success
 *             - 1 get als low threshold failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_als_low_threshold(veml7700_handle_t *handle, uint16_t *threshold);

/**
 * @brief     set power saving mode
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] mode power saving mode
 * @return    status code
 *            - 0 success
 *            - 1 set power saving mode failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_power_saving_mode(veml7700_handle_t *handle, veml7700_power_saving_mode_t mode);

/**
 * @brief      get power saving mode
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *mode pointer to a power saving mode buffer
 * @return     status code
 *             - 0 success
 *             - 1 get power saving mode failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_power_saving_mode(veml7700_handle_t *handle, veml7700_power_saving_mode_t *mode);

/**
 * @brief     enable or disable power saving
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] enable bool value
 * @return    status code
 *            - 0 success
 *            - 1 set power saving failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_power_saving(veml7700_handle_t *handle, veml7700_bool_t enable);

/**
 * @brief      get power saving status
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *enable pointer to a bool value buffer
 * @return     status code
 *             - 0 success
 *             - 1 get power saving failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_power_saving(veml7700_handle_t *handle, veml7700_bool_t *enable);

/**
 * @brief      get interrupt status
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[out] *low_threshold pointer to a low threshold buffer
 * @param[out] *high_threshold pointer to a high threshold buffer
 * @return     status code
 *             - 0 success
 *             - 1 get interrupt status failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_interrupt_status(veml7700_handle_t *handle, veml7700_bool_t *low_threshold, veml7700_bool_t *high_threshold);

/**
 * @}
 */

/**
 * @defgroup veml7700_extern_driver veml7700 extern driver function
 * @brief    veml7700 extern driver modules
 * @ingroup  veml7700_driver
 * @{
 */

/**
 * @brief     set the chip register
 * @param[in] *handle pointer to a veml7700 handle structure
 * @param[in] reg register address
 * @param[in] data set data
 * @return    status code
 *            - 0 success
 *            - 1 write failed
 *            - 2 handle is NULL
 *            - 3 handle is not initialized
 * @note      none
 */
uint8_t veml7700_set_reg(veml7700_handle_t *handle, uint8_t reg, uint16_t data);

/**
 * @brief      get the chip register
 * @param[in]  *handle pointer to a veml7700 handle structure
 * @param[in]  reg register address
 * @param[out] *data pointer to a data buffer
 * @return     status code
 *             - 0 success
 *             - 1 read failed
 *             - 2 handle is NULL
 *             - 3 handle is not initialized
 * @note       none
 */
uint8_t veml7700_get_reg(veml7700_handle_t *handle, uint8_t reg, uint16_t *data);

/**
 * @}
 */

/**
 * @}
 */

#ifdef __cplusplus
}
#endif

#endif
